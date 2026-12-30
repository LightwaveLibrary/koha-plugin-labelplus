package Koha::Plugin::Community::LabelPlus;

# This program is free software; you can redistribute it and/or modify it
# under the terms of the GNU General Public License as published by the Free
# Software Foundation; either version 3 of the License, or (at your option)
# any later version.

use Modern::Perl;

use base qw(Koha::Plugins::Base);

use JSON qw( decode_json );

use C4::Context;
use Koha::Patrons;

our $VERSION = '0.3.2';

our $metadata = {
    name            => 'Label Plus',
    author          => 'Label Plus contributors',
    description     => 'Drag-and-drop designer for barcode and spine labels on Avery sheets',
    date_authored   => '2026-12-30',
    date_updated    => '2026-12-30',
    minimum_version => '26.05.00.000',
    maximum_version => undef,
    version         => $VERSION,
};

sub new {
    my ( $class, $args ) = @_;
    $args->{metadata} = { %$metadata, class => $class };
    return $class->SUPER::new($args);
}

=head3 tool

The page itself. Everything it shows comes from the routes in openapi/api.json.

=cut

sub tool {
    my ($self) = @_;

    my $env    = C4::Context->userenv;
    my $patron = $env && Koha::Patrons->find( $env->{number} );

    my $template = $self->get_template( { file => 'templates/tool.tt' } );
    $template->param(
        version     => $VERSION,
        can_labels  => $patron && $patron->has_permission( { tools   => 'label_creator' } )   ? 1 : 0,
        can_reports => $patron && $patron->has_permission( { reports => 'execute_reports' } ) ? 1 : 0,
    );
    return $self->output_html( $template->output );
}

sub api_namespace { return 'labelplus' }

sub api_routes {
    my ($self) = @_;
    return decode_json( $self->mbf_read('openapi/api.json') );
}

sub install {
    my ($self) = @_;
    my $table = $self->get_qualified_table_name('designs');
    C4::Context->dbh->do(
        qq{
        CREATE TABLE IF NOT EXISTS `$table` (
            id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
            name VARCHAR(120) NOT NULL,
            design MEDIUMTEXT NOT NULL,
            updated_by INT NULL,
            updated_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
    }
    );
    return 1;
}

sub upgrade { return 1 }

sub uninstall {
    my ($self) = @_;
    my $table = $self->get_qualified_table_name('designs');
    C4::Context->dbh->do("DROP TABLE IF EXISTS `$table`");
    return 1;
}

1;
