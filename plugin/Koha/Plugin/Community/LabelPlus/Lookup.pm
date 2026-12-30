package Koha::Plugin::Community::LabelPlus::Lookup;

use Modern::Perl;

use C4::Circulation qw( barcodedecode );
use C4::Context;
use Koha::AuthorisedValues;
use Koha::ItemTypes;

use constant CHUNK => 500;

=head1 NAME

Koha::Plugin::Community::LabelPlus::Lookup - item details for labels

=head2 by_barcode

    my ( $items, $missing ) = by_barcode( \@barcodes );

Items come back in the order asked for, once each.

=cut

sub by_barcode {
    my ($barcodes) = @_;
    my @wanted = map { { asked => $_, key => lc( barcodedecode($_) // $_ ) } } @$barcodes;
    return _find( 'barcode', \@wanted );
}

=head2 by_itemnumber

    my ( $items, $missing ) = by_itemnumber( \@itemnumbers );

=cut

sub by_itemnumber {
    my ($numbers) = @_;
    return _find( 'itemnumber', [ map { { asked => $_, key => lc($_) } } @$numbers ] );
}

sub _find {
    my ( $column, $wanted ) = @_;

    my ( %seen, @keys );
    for my $w (@$wanted) { push @keys, $w->{key} unless $seen{ $w->{key} }++ }

    my %found;
    while ( my @some = splice @keys, 0, CHUNK ) {
        my $marks = join ',', ('?') x @some;
        my $rows  = C4::Context->dbh->selectall_arrayref(
            qq{
            SELECT i.itemnumber, i.barcode, i.itemcallnumber, i.enumchron, i.copynumber,
                   i.itype, i.ccode, i.location, b.title, b.author, br.branchname
            FROM items i
            JOIN biblio b USING (biblionumber)
            LEFT JOIN branches br ON br.branchcode = i.homebranch
            WHERE i.$column IN ($marks)
        }, { Slice => {} }, @some
        );
        $found{ lc $_->{$column} } = $_ for @$rows;
    }

    my $names = _names();
    my ( @items, @missing, %done );
    for my $w (@$wanted) {
        next if $done{ $w->{key} }++;
        my $row = $found{ $w->{key} };
        if   ($row) { push @items,   _label( $row, $names ) }
        else        { push @missing, "$w->{asked}" }
    }
    return ( \@items, \@missing );
}

sub _names {
    my %names;
    for my $category (qw( CCODE LOC )) {
        my $values = Koha::AuthorisedValues->search( { category => $category } );
        while ( my $v = $values->next ) { $names{$category}{ $v->authorised_value } = $v->lib }
    }
    my $types = Koha::ItemTypes->search;
    while ( my $t = $types->next ) { $names{ITYPE}{ $t->itemtype } = $t->description }
    return \%names;
}

# Every value is sent as a string, which is what the label engine expects.
sub _label {
    my ( $row, $names ) = @_;
    my $name = sub {
        my ( $category, $code ) = @_;
        return '' unless defined $code && length $code;
        return $names->{$category}{$code} // $code;
    };
    my %item = (
        itemnumber     => $row->{itemnumber},
        barcode        => $row->{barcode},
        callnumber     => $row->{itemcallnumber},
        title          => _tidy( $row->{title} ),
        author         => _tidy( $row->{author} ),
        library        => $row->{branchname},
        collection     => $name->( 'CCODE', $row->{ccode} ),
        collectioncode => $row->{ccode},
        location       => $name->( 'LOC', $row->{location} ),
        locationcode   => $row->{location},
        itemtype       => $name->( 'ITYPE', $row->{itype} ),
        volume         => $row->{enumchron},
        copy           => $row->{copynumber},
    );
    return { map { $_ => defined $item{$_} ? "$item{$_}" : '' } keys %item };
}

# Drops the punctuation that cataloguing rules leave at the end of a field.
sub _tidy {
    my ($text) = @_;
    $text //= '';
    $text =~ s{\s*[/:;,=]\s*$}{};
    $text =~ s{^\s+|\s+$}{}g;
    return $text;
}

1;
