//! Small provider-neutral line glyphs. These identify resource kinds, not traffic.
use pitwall_extension::{canvas::Shape, style::Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Root,
    Module,
    Compute,
    Database,
    Storage,
    Network,
    Queue,
    Function,
    Container,
    Identity,
    Config,
    Resource,
}

impl Glyph {
    /// Conservative provider/type hints; unknown types retain a neutral resource.
    /// Data sources have the same category as their corresponding resource type.
    pub fn resource(kind: &str) -> Self {
        let kind = kind.strip_prefix("data.").unwrap_or(kind);
        let families: &[(Glyph, &[&str])] = &[
            (
                Self::Queue,
                &[
                    "aws_sqs_",
                    "aws_sns_",
                    "aws_mq_",
                    "aws_kinesis_",
                    "aws_msk_",
                    "google_pubsub_",
                    "azurerm_servicebus_",
                    "azurerm_eventhub_",
                    "azurerm_eventgrid_",
                    "azurerm_storage_queue",
                ],
            ),
            (
                Self::Function,
                &[
                    "aws_lambda_",
                    "google_cloudfunctions_",
                    "google_cloudfunctions2_",
                    "azurerm_function_app",
                    "azurerm_linux_function_app",
                    "azurerm_windows_function_app",
                ],
            ),
            (
                Self::Identity,
                &[
                    "aws_iam_",
                    "aws_kms_",
                    "aws_secretsmanager_",
                    "aws_sso",
                    "aws_cognito_",
                    "google_service_account",
                    "google_project_iam_",
                    "azurerm_role_assignment",
                    "azurerm_role_definition",
                    "azurerm_user_assigned_identity",
                    "azurerm_key_vault_",
                    "kubernetes_service_account",
                    "kubernetes_role",
                    "kubernetes_cluster_role",
                    "tls_",
                ],
            ),
            (
                Self::Database,
                &[
                    "aws_db_",
                    "aws_rds_",
                    "aws_docdb_",
                    "aws_dynamodb_",
                    "aws_neptune_",
                    "aws_redshift_",
                    "aws_elasticache_",
                    "google_sql_",
                    "google_bigtable_",
                    "google_spanner_",
                    "google_firestore_",
                    "azurerm_postgresql_",
                    "azurerm_mysql_",
                    "azurerm_mssql_",
                    "azurerm_cosmosdb_",
                    "azurerm_redis_",
                ],
            ),
            (
                Self::Storage,
                &[
                    "aws_s3_",
                    "aws_ebs_",
                    "aws_efs_",
                    "aws_fsx_",
                    "google_storage_",
                    "google_compute_disk",
                    "azurerm_storage_",
                    "azurerm_managed_disk",
                    "kubernetes_persistent_volume",
                ],
            ),
            (
                Self::Container,
                &[
                    "aws_ecs_",
                    "aws_eks_",
                    "aws_ecr_",
                    "google_container_",
                    "google_cloud_run_",
                    "azurerm_kubernetes_",
                    "azurerm_container_",
                    "kubernetes_deployment",
                    "kubernetes_stateful_set",
                    "kubernetes_daemon_set",
                    "kubernetes_pod",
                    "kubernetes_replication_controller",
                    "helm_release",
                ],
            ),
            (
                Self::Compute,
                &[
                    "aws_instance",
                    "aws_launch_template",
                    "aws_autoscaling_",
                    "aws_ami",
                    "google_compute_instance",
                    "azurerm_linux_virtual_machine",
                    "azurerm_windows_virtual_machine",
                    "azurerm_virtual_machine",
                    "openstack_compute_instance_",
                    "digitalocean_droplet",
                    "vsphere_virtual_machine",
                ],
            ),
            (
                Self::Network,
                &[
                    "aws_vpc",
                    "aws_subnet",
                    "aws_route",
                    "aws_security_group",
                    "aws_network_",
                    "aws_internet_gateway",
                    "aws_nat_gateway",
                    "aws_eip",
                    "aws_lb",
                    "aws_alb",
                    "aws_elb",
                    "google_compute_network",
                    "google_compute_subnetwork",
                    "google_compute_firewall",
                    "google_compute_router",
                    "google_compute_forwarding_rule",
                    "google_compute_address",
                    "google_dns_",
                    "azurerm_virtual_network",
                    "azurerm_subnet",
                    "azurerm_network_",
                    "azurerm_public_ip",
                    "azurerm_lb",
                    "cloudflare_record",
                    "cloudflare_zone",
                    "kubernetes_service",
                    "kubernetes_ingress",
                    "kubernetes_network_policy",
                ],
            ),
            (
                Self::Config,
                &[
                    "local_file",
                    "local_sensitive_file",
                    "null_resource",
                    "terraform_data",
                    "random_",
                    "time_",
                    "kubernetes_config_map",
                    "kubernetes_secret",
                ],
            ),
        ];
        families
            .iter()
            .find_map(|(glyph, prefixes)| {
                prefixes
                    .iter()
                    .any(|prefix| kind.starts_with(prefix))
                    .then_some(*glyph)
            })
            .unwrap_or(Self::Resource)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Root => "Root module",
            Self::Module => "Module",
            Self::Compute => "Compute",
            Self::Database => "Database",
            Self::Storage => "Storage",
            Self::Network => "Network",
            Self::Queue => "Messaging",
            Self::Function => "Function",
            Self::Container => "Container",
            Self::Identity => "Identity",
            Self::Config => "Configuration",
            Self::Resource => "Resource",
        }
    }

    /// Paths share a 24×24 coordinate system, so geometry scales with the canvas.
    pub fn paths(self) -> &'static [&'static [(f32, f32)]] {
        match self {
            Self::Root => &[
                &[(2., 10.), (12., 2.), (22., 10.)],
                &[(5., 9.), (5., 22.), (19., 22.), (19., 9.)],
                &[(10., 22.), (10., 15.), (14., 15.), (14., 22.)],
            ],
            Self::Module => &[&[
                (2., 5.),
                (9., 5.),
                (12., 8.),
                (22., 8.),
                (22., 21.),
                (2., 21.),
                (2., 5.),
            ]],
            Self::Compute => &[
                &[(6., 6.), (18., 6.), (18., 18.), (6., 18.), (6., 6.)],
                &[(9., 9.), (15., 9.), (15., 15.), (9., 15.), (9., 9.)],
                &[(9., 2.), (9., 6.)],
                &[(15., 2.), (15., 6.)],
                &[(9., 18.), (9., 22.)],
                &[(15., 18.), (15., 22.)],
                &[(2., 9.), (6., 9.)],
                &[(2., 15.), (6., 15.)],
                &[(18., 9.), (22., 9.)],
                &[(18., 15.), (22., 15.)],
            ],
            Self::Database => &[
                &[
                    (3., 6.),
                    (5., 3.),
                    (12., 2.),
                    (19., 3.),
                    (21., 6.),
                    (19., 9.),
                    (12., 10.),
                    (5., 9.),
                    (3., 6.),
                ],
                &[
                    (3., 6.),
                    (3., 18.),
                    (5., 21.),
                    (12., 22.),
                    (19., 21.),
                    (21., 18.),
                    (21., 6.),
                ],
                &[(3., 12.), (5., 15.), (12., 16.), (19., 15.), (21., 12.)],
            ],
            Self::Storage => &[
                &[
                    (3., 5.),
                    (6., 2.),
                    (18., 2.),
                    (21., 5.),
                    (18., 8.),
                    (6., 8.),
                    (3., 5.),
                ],
                &[(3., 5.), (5., 21.), (19., 21.), (21., 5.)],
                &[(9., 12.), (15., 12.)],
            ],
            Self::Network => &[
                &[(9., 2.), (15., 2.), (15., 8.), (9., 8.), (9., 2.)],
                &[(2., 16.), (8., 16.), (8., 22.), (2., 22.), (2., 16.)],
                &[(16., 16.), (22., 16.), (22., 22.), (16., 22.), (16., 16.)],
                &[(12., 8.), (12., 12.)],
                &[(5., 16.), (5., 12.), (19., 12.), (19., 16.)],
            ],
            Self::Queue => &[
                &[(3., 2.), (21., 2.), (21., 7.), (3., 7.), (3., 2.)],
                &[(3., 10.), (21., 10.), (21., 15.), (3., 15.), (3., 10.)],
                &[(3., 18.), (21., 18.), (21., 23.), (3., 23.), (3., 18.)],
            ],
            Self::Function => &[&[(6., 3.), (10., 3.), (20., 21.)], &[(13., 10.), (5., 21.)]],
            Self::Container => &[
                &[(2., 3.), (10., 3.), (10., 11.), (2., 11.), (2., 3.)],
                &[(14., 3.), (22., 3.), (22., 11.), (14., 11.), (14., 3.)],
                &[(8., 15.), (16., 15.), (16., 23.), (8., 23.), (8., 15.)],
            ],
            Self::Identity => &[
                &[
                    (12., 2.),
                    (21., 6.),
                    (20., 15.),
                    (17., 20.),
                    (12., 23.),
                    (7., 20.),
                    (4., 15.),
                    (3., 6.),
                    (12., 2.),
                ],
                &[
                    (10., 9.),
                    (14., 9.),
                    (14., 13.),
                    (12., 15.),
                    (10., 13.),
                    (10., 9.),
                ],
                &[(12., 15.), (12., 18.)],
            ],
            Self::Config => &[
                &[(5., 2.), (5., 6.)],
                &[(5., 10.), (5., 22.)],
                &[(2., 6.), (8., 6.), (8., 10.), (2., 10.), (2., 6.)],
                &[(12., 2.), (12., 14.)],
                &[(12., 18.), (12., 22.)],
                &[(9., 14.), (15., 14.), (15., 18.), (9., 18.), (9., 14.)],
                &[(19., 2.), (19., 8.)],
                &[(19., 12.), (19., 22.)],
                &[(16., 8.), (22., 8.), (22., 12.), (16., 12.), (16., 8.)],
            ],
            Self::Resource => &[
                &[
                    (12., 2.),
                    (22., 7.),
                    (22., 17.),
                    (12., 22.),
                    (2., 17.),
                    (2., 7.),
                    (12., 2.),
                ],
                &[(2., 7.), (12., 12.), (22., 7.)],
                &[(12., 12.), (12., 22.)],
            ],
        }
    }
}

pub fn draw(glyph: Glyph, x: f32, y: f32, size: f32, color: Token) -> Vec<Shape> {
    let scale = size / 24.;
    glyph
        .paths()
        .iter()
        .map(|points| {
            let mut path = Shape::path().move_to(x + points[0].0 * scale, y + points[0].1 * scale);
            for &(px, py) in &points[1..] {
                path = path.line_to(x + px * scale, y + py * scale);
            }
            path.stroke(color, 1.8 * scale)
        })
        .collect()
}
