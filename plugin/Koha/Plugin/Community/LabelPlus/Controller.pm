package Koha::Plugin::Community::LabelPlus::Controller;

use Modern::Perl;

use Mojo::Base 'Mojolicious::Controller';

use JSON;
use Mojo::JSON ();
use Try::Tiny  qw( catch try );

use C4::Context;
use C4::Reports::Guided qw( execute_query get_saved_reports );
use Koha::AuthorisedValues;
use Koha::ItemTypes;
use Koha::Libraries;
use Koha::Patron::Categories;
use Koha::Reports;

use Koha::Plugin::Community::LabelPlus;
use Koha::Plugin::Community::LabelPlus::Lookup;

use constant MAX_ITEMS => 5000;

my %ASSETS = (
    'favicon.ico'             => 'image/x-icon',
    'app.js'                  => 'text/javascript; charset=utf-8',
    'index.css'               => 'text/css; charset=utf-8',
    'labelplus_core_bg.wasm'  => 'application/wasm',
    'atkinson-regular.woff2'  => 'font/woff2',
    'atkinson-bold.woff2'     => 'font/woff2',
);

my $lookup = 'Koha::Plugin::Community::LabelPlus::Lookup';

=head1 API

=head3 asset

The core static route sends no content type, and browsers refuse module
scripts without one, so the page's own files are served here.

=cut

sub asset {
    my $c    = shift->openapi->valid_input or return;
    my $name = $c->param('file');
    my $type = $ASSETS{$name} or return $c->render( status => 404, openapi => { error => 'File not found' } );
    my $file = Mojo::Asset::File->new( path => Koha::Plugin::Community::LabelPlus->new->bundle_path . "/dist/$name" );
    return $c->render( status => 404, openapi => { error => 'File not found' } ) unless $file->is_file;
    $c->res->headers->content_type($type);
    # The version is part of the address, so a new release is never stale.
    $c->res->headers->cache_control('public, max-age=31536000, immutable');
    return $c->reply->asset($file);
}

=head3 items

=cut

sub items {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $barcodes = $c->req->json->{barcodes};
        my ( $items, $missing ) = $lookup->can('by_barcode')->($barcodes);
        return $c->render( status => 200, openapi => { items => $items, missing => $missing } );
    } catch { $c->unhandled_exception($_) };
}

=head3 reports

Reports whose SQL mentions barcodes or item numbers are marked as likely.

=cut

sub reports {
    my $c = shift->openapi->valid_input or return;
    return try {
        my @list = map {
            {
                id     => int $_->{id},
                name   => $_->{report_name} // '',
                group  => $_->{groupname} // $_->{report_group} // '',
                likely => ( $_->{savedsql} // '' ) =~ /\b(?:barcode|itemnumber)\b/i ? Mojo::JSON->true : Mojo::JSON->false,
            }
        } @{ get_saved_reports() };
        return $c->render( status => 200, openapi => \@list );
    } catch { $c->unhandled_exception($_) };
}

=head3 report

One report, with the questions it asks before it runs.

=cut

sub report {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $report = Koha::Reports->find( $c->param('report_id') )
            or return $c->render( status => 404, openapi => { error => 'Report not found' } );
        return $c->render(
            status  => 200,
            openapi => {
                id     => int $report->id,
                name   => $report->report_name // '',
                notes  => $report->notes       // '',
                params => _questions( $report->savedsql ),
            }
        );
    } catch { $c->unhandled_exception($_) };
}

=head3 run_report

Runs a saved report through Koha's own report code, so its checks, limits and
logging all apply, then looks up the items it names.

=cut

sub run_report {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $report = Koha::Reports->find( $c->param('report_id') )
            or return $c->render( status => 404, openapi => { error => 'Report not found' } );

        my $answers   = $c->req->json->{params} // {};
        my @questions = @{ _questions( $report->savedsql ) };
        my @names     = map { $_->{name} } @questions;
        my @values    = map { $answers->{$_} // '' } @names;

        my ( $sql, $links );
        my $busy = try {
            ( $sql, $links ) = $report->prep_report( \@names, \@values );
            0;
        } catch {
            die $_ unless ref $_ && ref $_ =~ /^Koha::Exceptions::Report::/;
            1;
        };
        return $c->render( status => 409, openapi => { error => 'You already have reports running. Try again when they finish.' } )
            if $busy;

        my ( $sth, $error ) = execute_query( { sql => $sql, limit => MAX_ITEMS + 1, report_id => $report->id } );
        if ( $error || !$sth ) {
            my $why = ref $error ? $error->{queryerr} // $error->{sqlerr} // $error->{passworderr} : $error;
            return $c->render( status => 400, openapi => { error => 'Koha could not run this report. ' . ( $why // '' ) } );
        }

        my ( $kind, $column ) = _item_column( $sth->{NAME}, $links );
        return $c->render(
            status  => 400,
            openapi => { error => 'This report has no barcode or itemnumber column, so there is nothing to print.' }
        ) unless $kind;

        my @found;
        my $more = 0;
        while ( my $row = $sth->fetchrow_arrayref ) {
            my $value = $row->[$column];
            next unless defined $value && length $value;
            if ( @found == MAX_ITEMS ) { $more = 1; last }
            push @found, $value;
        }
        $sth->finish;

        my ( $items, $missing ) = $lookup->can("by_$kind")->( \@found );
        return $c->render(
            status  => 200,
            openapi => {
                items   => $items,
                # An item number that matches nothing is no use as a barcode.
                missing => $kind eq 'barcode' ? $missing : [],
                more    => $more ? Mojo::JSON->true : Mojo::JSON->false,
            }
        );
    } catch { $c->unhandled_exception($_) };
}

=head3 batches, batch

Batches made in Koha's own label creator.

=cut

sub batches {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $rows = C4::Context->dbh->selectall_arrayref(
            q{
            SELECT batch_id, MAX(description) AS description, COUNT(*) AS items, DATE(MAX(timestamp)) AS changed
            FROM creator_batches
            WHERE creator = 'Labels' AND item_number IS NOT NULL
            GROUP BY batch_id ORDER BY batch_id DESC LIMIT 200
        }, { Slice => {} }
        );
        return $c->render(
            status  => 200,
            openapi => [
                map { { id => int $_->{batch_id}, name => $_->{description} // '', items => int $_->{items}, changed => $_->{changed} } }
                    @$rows
            ]
        );
    } catch { $c->unhandled_exception($_) };
}

sub batch {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $numbers = C4::Context->dbh->selectcol_arrayref(
            q{
            SELECT item_number FROM creator_batches
            WHERE creator = 'Labels' AND batch_id = ? AND item_number IS NOT NULL ORDER BY label_id
        }, undef, $c->param('batch_id')
        );
        return $c->render( status => 404, openapi => { error => 'Batch not found' } ) unless @$numbers;
        my ($items) = $lookup->can('by_itemnumber')->($numbers);
        return $c->render( status => 200, openapi => { items => $items, missing => [] } );
    } catch { $c->unhandled_exception($_) };
}

=head3 designs, add_design, update_design, delete_design

Saved designs, shared by everyone who can make labels.

=cut

sub designs {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $table = _designs_table();
        my $rows  = C4::Context->dbh->selectall_arrayref( "SELECT id, name, design FROM `$table` ORDER BY name, id", { Slice => {} } );
        return $c->render( status => 200, openapi => [ map { _design($_) } @$rows ] );
    } catch { $c->unhandled_exception($_) };
}

sub add_design {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $table = _designs_table();
        my $body  = $c->req->json;
        my $dbh   = C4::Context->dbh;
        return $c->render( status => 400, openapi => { error => 'An image on this label is not a PNG or JPEG, or is too large' } )
            if _bad_image( $body->{design} );
        $dbh->do(
            "INSERT INTO `$table` (name, design, updated_by) VALUES (?, ?, ?)", undef,
            $body->{name}, _to_text( $body->{design} ), $c->stash('koha.user')->borrowernumber
        );
        my $id = $dbh->last_insert_id( undef, undef, $table, 'id' );
        return $c->render( status => 201, openapi => { id => int $id, name => $body->{name}, design => $body->{design} } );
    } catch { $c->unhandled_exception($_) };
}

sub update_design {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $table = _designs_table();
        my $id    = $c->param('design_id');
        my $body  = $c->req->json;
        my $dbh   = C4::Context->dbh;
        return $c->render( status => 400, openapi => { error => 'An image on this label is not a PNG or JPEG, or is too large' } )
            if _bad_image( $body->{design} );
        return $c->render( status => 404, openapi => { error => 'Design not found' } )
            unless $dbh->selectrow_array( "SELECT id FROM `$table` WHERE id = ?", undef, $id );
        $dbh->do(
            "UPDATE `$table` SET name = ?, design = ?, updated_by = ? WHERE id = ?", undef,
            $body->{name}, _to_text( $body->{design} ), $c->stash('koha.user')->borrowernumber, $id
        );
        return $c->render( status => 200, openapi => { id => int $id, name => $body->{name}, design => $body->{design} } );
    } catch { $c->unhandled_exception($_) };
}

sub delete_design {
    my $c = shift->openapi->valid_input or return;
    return try {
        my $table = _designs_table();
        my $gone  = C4::Context->dbh->do( "DELETE FROM `$table` WHERE id = ?", undef, $c->param('design_id') );
        return $c->render( status => 404, openapi => { error => 'Design not found' } ) if $gone == 0;
        return $c->render( status => 204, openapi => undef );
    } catch { $c->unhandled_exception($_) };
}

# Saved labels are shared between staff, so a picture must be plain PNG or JPEG
# data. That leaves out SVG, which can carry scripts, and links to other sites.
sub _bad_image {
    my ($design) = @_;
    my $elements = $design->{elements} // [];
    return 1 unless ref $elements eq 'ARRAY';
    for my $e (@$elements) {
        return 1 unless ref $e eq 'HASH';
        my $image = $e->{image} // '';
        next if $image eq '';
        return 1 if ref $image || length $image > 1_000_000;
        return 1 unless $image =~ m{\Adata:image/(?:png|jpeg);base64,[A-Za-z0-9+/]++={0,2}\z};
    }
    return 0;
}

sub _designs_table { return Koha::Plugin::Community::LabelPlus->new->get_qualified_table_name('designs') }

# The column holds characters, not bytes: DBI does the encoding.
sub _to_text { return JSON->new->canonical->encode( $_[0] ) }

sub _design {
    my ($row) = @_;
    return { id => int $row->{id}, name => $row->{name}, design => JSON->new->decode( $row->{design} ) };
}

# Finds the column that names items. A report may label it, as in
# [[items.itemnumber|Item]], and $links then says what is behind the label.
sub _item_column {
    my ( $headings, $links ) = @_;
    for my $kind (qw( barcode itemnumber )) {
        for my $i ( 0 .. $#$headings ) {
            my $real = lc( $links->{ $headings->[$i] } // $headings->[$i] );
            return ( $kind, $i ) if $real eq $kind;
        }
    }
    return;
}

# Turns <<Label|type:option>> markers into form fields, once per marker.
sub _questions {
    my ($sql) = @_;
    my ( @questions, %seen );
    while ( ( $sql // '' ) =~ /<<([^<>]+)>>/g ) {
        my $name = $1;
        next if $seen{$name}++;
        my ( $label,  $kind )   = split /\|/, $name, 2;
        my ( $source, $option ) = split /:/, $kind // '', 2;
        s/^\s+|\s+$//g for grep { defined } $label, $source, $option;
        my %q = ( name => $name, label => $label, type => 'text' );
        if ( ( $source // '' ) eq 'date' ) { $q{type} = 'date' }
        elsif ( ( $source // '' ) eq 'list' ) { $q{type} = 'list' }
        elsif ( length( $source // '' ) ) {
            $q{type}    = ( $option // '' ) eq 'in' ? 'many' : 'choice';
            $q{all}     = ( $option // '' ) eq 'all' ? Mojo::JSON->true : Mojo::JSON->false;
            $q{options} = _options($source);
        }
        push @questions, \%q;
    }
    return \@questions;
}

sub _options {
    my ($source) = @_;
    my $dbh   = C4::Context->dbh;
    my $pairs = sub { [ map { { value => "$_->[0]", label => ( $_->[1] // '' ) ne '' ? "$_->[1]" : "$_->[0]" } } @_ ] };
    return $pairs->( map { [ $_->branchcode, $_->branchname ] } Koha::Libraries->search( {}, { order_by => 'branchname' } )->as_list )
        if $source eq 'branches';
    return $pairs->( map { [ $_->itemtype, $_->description ] } Koha::ItemTypes->search( {}, { order_by => 'description' } )->as_list )
        if $source eq 'itemtypes';
    return $pairs->( map { [ $_->categorycode, $_->description ] }
            Koha::Patron::Categories->search( {}, { order_by => 'description' } )->as_list )
        if $source eq 'categorycode';
    my %tables = (
        biblio_framework => 'SELECT frameworkcode, frameworktext FROM biblio_framework ORDER BY frameworktext',
        cn_source        => 'SELECT cn_source, description FROM class_sources WHERE used = 1 ORDER BY description',
        cash_registers   => 'SELECT id, name FROM cash_registers ORDER BY name',
        debit_types      => 'SELECT code, description FROM account_debit_types ORDER BY code',
        credit_types     => 'SELECT code, description FROM account_credit_types ORDER BY code',
    );
    if ( my $query = $tables{$source} ) {
        my @rows = @{ $dbh->selectall_arrayref($query) };
        unshift @rows, [ '', 'Default' ] if $source eq 'biblio_framework';
        return $pairs->(@rows);
    }
    return $pairs->( map { [ $_->authorised_value, $_->lib ] }
            Koha::AuthorisedValues->search( { category => $source }, { order_by => 'lib' } )->as_list );
}

1;
