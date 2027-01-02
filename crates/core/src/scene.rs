//! Scene graph entities: React Flow styled Node cards, Ports/Handles, and animated Edges.

use crate::spatial::{RTree, SpatialEntry};
use crate::{Point, Rect};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type NodeId = u64;
pub type EdgeId = u64;
pub type PortId = u64;
pub type GroupId = u64;
pub type PageId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const SLATE_900: Self = Self::new(0.06, 0.09, 0.16, 1.0);
    pub const INDIGO_500: Self = Self::new(0.39, 0.40, 0.95, 1.0);
    pub const SLATE_400: Self = Self::new(0.58, 0.64, 0.72, 1.0);

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub fn to_css_hex(self) -> String {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
    Double,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PortDensity {
    #[default]
    Auto,
    Fixed(u8),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolLayer {
    pub shape: ShapeKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fill: ColorRgba,
    pub stroke: ColorRgba,
    #[serde(default)]
    pub z_offset: f32,
    #[serde(default)]
    pub depth: f32,
    #[serde(default)]
    pub stroke_width: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErTableRow {
    pub badge: String,
    pub name: String,
    pub col_type: String,
    pub extra: String,
}

/// Parse pipe-delimited `ErTable` column/index rows from `node.body`:
/// `PK | id | uuid | NOT NULL`
/// `FK | user_id | uuid | -> users.id`
/// `UQ | email | varchar(255) | NOT NULL`
/// `IDX | created_at | timestamptz | DESC`
/// `- | status | varchar(32) | 'active'`
pub fn parse_er_table_rows(body: &str) -> Vec<ErTableRow> {
    let mut rows = Vec::new();
    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
        match parts.len() {
            1 => rows.push(ErTableRow {
                badge: String::new(),
                name: parts[0].to_string(),
                col_type: String::new(),
                extra: String::new(),
            }),
            2 => rows.push(ErTableRow {
                badge: String::new(),
                name: parts[0].to_string(),
                col_type: parts[1].to_string(),
                extra: String::new(),
            }),
            3 => rows.push(ErTableRow {
                badge: parts[0].to_ascii_uppercase(),
                name: parts[1].to_string(),
                col_type: parts[2].to_string(),
                extra: String::new(),
            }),
            _ => rows.push(ErTableRow {
                badge: parts[0].to_ascii_uppercase(),
                name: parts[1].to_string(),
                col_type: parts[2].to_string(),
                extra: parts[3..].join(" | "),
            }),
        }
    }
    rows
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderTreeItem {
    pub label: String,
    pub depth: u8,
    pub is_folder: bool,
    pub expanded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ChartKind {
    #[default]
    Bar,
    Line,
    Area,
    Pie,
    Donut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartDataPoint {
    pub label: String,
    pub value: f32,
    #[serde(default)]
    pub color: Option<ColorRgba>,
}

fn default_timeline_span() -> f32 {
    0.25
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineItem {
    pub date: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub progress: f32,
    #[serde(default)]
    pub start: f32,
    #[serde(default = "default_timeline_span")]
    pub span: f32,
    #[serde(default)]
    pub color: Option<ColorRgba>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerRow {
    pub node_id: NodeId,
    pub depth: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SymbolIcon {
    // AWS Compute & Containers
    AwsEc2,
    AwsLambda,
    AwsEcs,
    AwsEks,
    AwsEcr,
    AwsFargate,
    AwsAppRunner,
    AwsElasticBeanstalk,
    AwsLightsail,
    AwsBatch,
    AwsOutposts,
    // AWS Storage
    AwsS3,
    AwsEbs,
    AwsEfs,
    AwsGlacier,
    AwsBackup,
    // AWS Database
    AwsRds,
    AwsDynamoDb,
    AwsAurora,
    AwsElastiCache,
    AwsRedshift,
    AwsDocumentDb,
    AwsNeptune,
    AwsTimestream,
    AwsMemoryDb,
    AwsKeyspaces,
    // AWS Networking
    AwsVpc,
    AwsApiGateway,
    AwsCloudFront,
    AwsRoute53,
    AwsElb,
    AwsDirectConnect,
    AwsTransitGateway,
    AwsPrivateLink,
    AwsGlobalAccelerator,
    AwsNatGateway,
    // AWS Messaging & App Integration
    AwsSqs,
    AwsSns,
    AwsEventBridge,
    AwsStepFunctions,
    AwsAppSync,
    AwsSes,
    AwsMq,
    AwsAmplify,
    // AWS Analytics & Streaming
    AwsMsk,
    AwsFlink,
    AwsKinesis,
    AwsDataFirehose,
    AwsAthena,
    AwsGlue,
    AwsEmr,
    AwsOpenSearch,
    AwsQuickSight,
    AwsLakeFormation,
    // AWS Security, Governance & DevOps
    AwsIam,
    AwsCognito,
    AwsKms,
    AwsWaf,
    AwsShield,
    AwsGuardDuty,
    AwsSecretsManager,
    AwsCloudWatch,
    AwsCloudTrail,
    AwsConfig,
    AwsOrganizations,
    AwsCodePipeline,
    AwsCodeBuild,
    AwsXRay,
    AwsSsm,
    AwsCloudFormation,
    // AWS AI / ML
    AwsBedrock,
    AwsSageMaker,
    AwsRekognition,
    AwsTextract,
    AwsPolly,
    AwsQ,
    // Azure Compute
    AzureVm,
    AzureAks,
    AzureFunctions,
    AzureAppService,
    AzureContainerApps,
    AzureContainerInstances,
    AzureSpringApps,
    // Azure Storage
    AzureBlob,
    AzureFiles,
    AzureDisk,
    AzureDataLake,
    // Azure Database
    AzureSql,
    AzureCosmosDb,
    AzurePostgres,
    AzureRedis,
    AzureSynapse,
    // Azure Networking
    AzureVnet,
    AzureFrontDoor,
    AzureAppGateway,
    AzureLoadBalancer,
    AzureDns,
    AzureFirewall,
    AzureApiManagement,
    // Azure Messaging & Integration
    AzureServiceBus,
    AzureEventHubs,
    AzureEventGrid,
    AzureLogicApps,
    // Azure Security & Ops
    AzureEntraId,
    AzureKeyVault,
    AzureMonitor,
    AzureDevOps,
    // Azure AI / ML
    AzureOpenAi,
    AzureAiSearch,
    // GCP
    GcpCloudRun,
    GcpGke,
    GcpBigQuery,
    GcpPubSub,
    GcpCloudStorage,
    GcpCloudSql,
    // Infra & DevOps
    Kubernetes,
    Docker,
    Postgres,
    Redis,
    Kafka,
    Nginx,
    LoadBalancer,
    Cdn,
    Git,
    CiCd,
    VirtualMachine,
    Disk,
    Router,
    Switch,
    Firewall,
    Dns,
    Vpn,
    MessageQueue,
    Cache,
    Storage,
    Microservice,
    ServerNode,
    // Standard Icons
    User,
    Users,
    Globe,
    Lock,
    Key,
    Api,
    Webhook,
    Monitor,
    Terminal,
    AiModel,
    Browser,
    MobileApp,
    // Famous Developer Tools
    VsCode,
    Ide,
    Postman,
    GitHub,
    GitLab,
    Jenkins,
    Terraform,
    Ansible,
    Grafana,
    Prometheus,
    Elasticsearch,
    RabbitMq,
    ZooKeeper,
    Confluent,
    OpenShift,
    OpenTelemetry,
    Logstash,
    Kibana,
    Debezium,
    ApacheSpark,
    Snowflake,
    Airflow,
    Dbt,
    Istio,
    GraphQl,
    Keycloak,
    Jira,
    Slack,
    Figma,
    Swagger,
    // Microsoft 365 & Products
    MsTeams,
    MsOutlook,
    MsSharePoint,
    MsOneDrive,
    MsExcel,
    MsWord,
    MsPowerPoint,
    MsPowerBi,
    MsPowerAutomate,
    MsDefender,
    MsCopilot,
    MsSqlServer,
    // Team, Human, Agile & AI Agents
    HumanLead,
    Developer,
    ProductOwner,
    Stakeholder,
    Squad,
    HumanInLoop,
    Sprint,
    KanbanBoard,
    Backlog,
    UserStory,
    Standup,
    Retrospective,
    AiAgent,
    MultiAgent,
    Orchestrator,
    AgentTool,
    AgentMemory,
    RagPipeline,
    PromptTemplate,
    Guardrail,
}

/// Canonical silhouette shared by 2D symbol badges, 3D extruded symbols, and PNG/GIF exports
/// so every symbol has the exact same shape in both 2D and 3D modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolShape {
    Cylinder,
    ServerSquare,
    Shield,
    Hexagon,
    Cloud,
    Diamond,
    Circle,
    RoundedSquare,
}

impl SymbolIcon {
    pub fn canonical_shape(self) -> SymbolShape {
        match self {
            // Databases, Storage, Caches, Disks -> Circle (2D) / Cylinder (3D)
            SymbolIcon::AwsS3
            | SymbolIcon::AwsEbs
            | SymbolIcon::AwsEfs
            | SymbolIcon::AwsGlacier
            | SymbolIcon::AwsBackup
            | SymbolIcon::AwsRds
            | SymbolIcon::AwsDynamoDb
            | SymbolIcon::AwsAurora
            | SymbolIcon::AwsElastiCache
            | SymbolIcon::AwsRedshift
            | SymbolIcon::AwsDocumentDb
            | SymbolIcon::AwsNeptune
            | SymbolIcon::AwsTimestream
            | SymbolIcon::AwsMemoryDb
            | SymbolIcon::AwsKeyspaces
            | SymbolIcon::AzureBlob
            | SymbolIcon::AzureFiles
            | SymbolIcon::AzureDisk
            | SymbolIcon::AzureDataLake
            | SymbolIcon::AzureSql
            | SymbolIcon::AzureCosmosDb
            | SymbolIcon::AzurePostgres
            | SymbolIcon::AzureRedis
            | SymbolIcon::AzureSynapse
            | SymbolIcon::GcpBigQuery
            | SymbolIcon::GcpCloudStorage
            | SymbolIcon::GcpCloudSql
            | SymbolIcon::Postgres
            | SymbolIcon::Redis
            | SymbolIcon::Disk
            | SymbolIcon::Cache
            | SymbolIcon::Storage
            | SymbolIcon::Elasticsearch
            | SymbolIcon::Snowflake
            | SymbolIcon::MsSqlServer
            | SymbolIcon::AgentMemory => SymbolShape::Cylinder,

            // Servers, Compute, Containers, Brokers -> Square (2D) / Server Rack Tower (3D)
            SymbolIcon::AwsEc2
            | SymbolIcon::AwsEcs
            | SymbolIcon::AwsEks
            | SymbolIcon::AwsEcr
            | SymbolIcon::AwsFargate
            | SymbolIcon::AwsAppRunner
            | SymbolIcon::AwsElasticBeanstalk
            | SymbolIcon::AwsLightsail
            | SymbolIcon::AwsBatch
            | SymbolIcon::AwsOutposts
            | SymbolIcon::AzureVm
            | SymbolIcon::AzureAks
            | SymbolIcon::AzureContainerApps
            | SymbolIcon::AzureContainerInstances
            | SymbolIcon::AzureAppService
            | SymbolIcon::AzureSpringApps
            | SymbolIcon::GcpCloudRun
            | SymbolIcon::GcpGke
            | SymbolIcon::Kubernetes
            | SymbolIcon::Docker
            | SymbolIcon::Kafka
            | SymbolIcon::Nginx
            | SymbolIcon::VirtualMachine
            | SymbolIcon::ServerNode
            | SymbolIcon::Microservice
            | SymbolIcon::RabbitMq
            | SymbolIcon::MessageQueue
            | SymbolIcon::AwsMsk
            | SymbolIcon::AwsMq
            | SymbolIcon::AzureServiceBus
            | SymbolIcon::AzureEventHubs => SymbolShape::ServerSquare,

            // Security, Firewalls, Auth, Secrets, Locks -> Shield (2D & 3D)
            SymbolIcon::AwsIam
            | SymbolIcon::AwsCognito
            | SymbolIcon::AwsKms
            | SymbolIcon::AwsWaf
            | SymbolIcon::AwsShield
            | SymbolIcon::AwsGuardDuty
            | SymbolIcon::AwsSecretsManager
            | SymbolIcon::AzureFirewall
            | SymbolIcon::AzureEntraId
            | SymbolIcon::AzureKeyVault
            | SymbolIcon::Firewall
            | SymbolIcon::Vpn
            | SymbolIcon::Lock
            | SymbolIcon::Key
            | SymbolIcon::MsDefender
            | SymbolIcon::Guardrail => SymbolShape::Shield,

            // Clouds, CDNs, Global Edge -> Cloud (2D & 3D)
            SymbolIcon::AwsCloudFront
            | SymbolIcon::AzureFrontDoor
            | SymbolIcon::Cdn
            | SymbolIcon::Globe
            | SymbolIcon::MsOneDrive => SymbolShape::Cloud,

            // Networking, Gateways, Load Balancers, APIs, Serverless -> Hexagon (2D & 3D)
            SymbolIcon::AwsVpc
            | SymbolIcon::AwsApiGateway
            | SymbolIcon::AwsRoute53
            | SymbolIcon::AwsElb
            | SymbolIcon::AwsDirectConnect
            | SymbolIcon::AwsTransitGateway
            | SymbolIcon::AwsPrivateLink
            | SymbolIcon::AwsGlobalAccelerator
            | SymbolIcon::AwsNatGateway
            | SymbolIcon::AwsLambda
            | SymbolIcon::AwsStepFunctions
            | SymbolIcon::AwsAppSync
            | SymbolIcon::AwsEventBridge
            | SymbolIcon::AwsSqs
            | SymbolIcon::AwsSns
            | SymbolIcon::AzureVnet
            | SymbolIcon::AzureAppGateway
            | SymbolIcon::AzureLoadBalancer
            | SymbolIcon::AzureDns
            | SymbolIcon::AzureApiManagement
            | SymbolIcon::AzureFunctions
            | SymbolIcon::AzureLogicApps
            | SymbolIcon::AzureEventGrid
            | SymbolIcon::GcpPubSub
            | SymbolIcon::LoadBalancer
            | SymbolIcon::Router
            | SymbolIcon::Switch
            | SymbolIcon::Dns
            | SymbolIcon::Api
            | SymbolIcon::Webhook
            | SymbolIcon::Postman
            | SymbolIcon::Swagger
            | SymbolIcon::MsPowerAutomate => SymbolShape::Hexagon,

            // AI / ML / Analytics / Monitoring -> Diamond (2D & 3D)
            SymbolIcon::AwsBedrock
            | SymbolIcon::AwsSageMaker
            | SymbolIcon::AwsRekognition
            | SymbolIcon::AwsTextract
            | SymbolIcon::AwsPolly
            | SymbolIcon::AwsQ
            | SymbolIcon::AzureOpenAi
            | SymbolIcon::AzureAiSearch
            | SymbolIcon::AiModel
            | SymbolIcon::AwsAthena
            | SymbolIcon::AwsGlue
            | SymbolIcon::AwsEmr
            | SymbolIcon::AwsKinesis
            | SymbolIcon::AwsDataFirehose
            | SymbolIcon::AwsFlink
            | SymbolIcon::AwsQuickSight
            | SymbolIcon::AwsLakeFormation
            | SymbolIcon::AwsOpenSearch
            | SymbolIcon::AwsCloudWatch
            | SymbolIcon::AwsCloudTrail
            | SymbolIcon::AwsXRay
            | SymbolIcon::Grafana
            | SymbolIcon::Prometheus
            | SymbolIcon::OpenTelemetry
            | SymbolIcon::Kibana
            | SymbolIcon::ApacheSpark
            | SymbolIcon::Dbt
            | SymbolIcon::AzureMonitor
            | SymbolIcon::MsPowerBi
            | SymbolIcon::MsCopilot
            | SymbolIcon::AiAgent
            | SymbolIcon::MultiAgent
            | SymbolIcon::Orchestrator => SymbolShape::Diamond,

            // Users / Actors -> Circle (2D & 3D Disc)
            SymbolIcon::User
            | SymbolIcon::Users
            | SymbolIcon::HumanLead
            | SymbolIcon::Developer
            | SymbolIcon::ProductOwner
            | SymbolIcon::Stakeholder
            | SymbolIcon::Squad
            | SymbolIcon::HumanInLoop
            | SymbolIcon::MsSharePoint
            | SymbolIcon::MsPowerPoint => SymbolShape::Circle,

            // IDEs, Browsers, Dev Tools, Mobile, Ops -> Rounded Square (2D & 3D)
            _ => SymbolShape::RoundedSquare,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShapeKind {
    ReactFlowCard,
    Rectangle,
    RoundedRect,
    Diamond,
    Ellipse,
    Cylinder,
    Parallelogram,
    Hexagon,
    Cloud,
    Actor,
    Document,
    Note,
    TextBox,
    Callout,
    Queue,
    Server,
    Firewall,
    Shield,
    GatewayXor,
    GatewayParallel,
    TimerEvent,
    Package,
    Component,
    Interface,
    BrowserWindow,
    MobileScreen,
    Section,
    ImageNode,
    SketchPad,
    FolderTree,
    ErTable,
    Collapsible,
    Subprocess,
    Delay,
    ManualInput,
    OffPage,
    Triangle,
    // 2.5D Isometric Models
    IsoCube,
    IsoServer,
    IsoDatabase,
    IsoPlatform,
    IsoRouter,
    IsoFirewall,
    IsoLoadBalancer,
    IsoDisk,
    IsoLaptop,
    IsoCloud,
    // Charts & Timelines
    Timeline,
    GanttChart,
    ChartGraph,
    CustomSvg { view_box: Rect, path_data: String },
}

impl ShapeKind {
    pub fn is_isometric_25d(&self) -> bool {
        matches!(
            self,
            ShapeKind::IsoCube
                | ShapeKind::IsoServer
                | ShapeKind::IsoDatabase
                | ShapeKind::IsoPlatform
                | ShapeKind::IsoRouter
                | ShapeKind::IsoFirewall
                | ShapeKind::IsoLoadBalancer
                | ShapeKind::IsoDisk
                | ShapeKind::IsoLaptop
                | ShapeKind::IsoCloud
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortDirection {
    Input,
    Output,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortSide {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub id: PortId,
    pub name: String,
    pub direction: PortDirection,
    pub side: PortSide,
    /// Normalized offset along the side (`0.0..=1.0`, default `0.5` for centered).
    pub offset: f32,
}

impl Port {
    pub fn new(
        id: PortId,
        name: impl Into<String>,
        direction: PortDirection,
        side: PortSide,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            direction,
            side,
            offset: 0.5,
        }
    }

    pub fn world_position(&self, node_bounds: &Rect) -> Point {
        let t = self.offset.clamp(0.0, 1.0);
        match self.side {
            PortSide::Top => Point::new(node_bounds.x + node_bounds.width * t, node_bounds.y),
            PortSide::Right => {
                Point::new(node_bounds.right(), node_bounds.y + node_bounds.height * t)
            }
            PortSide::Bottom => {
                Point::new(node_bounds.x + node_bounds.width * t, node_bounds.bottom())
            }
            PortSide::Left => Point::new(node_bounds.x, node_bounds.y + node_bounds.height * t),
        }
    }
}

/// Optional persistent blinking status indicator on a symbol/node (off by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NodeStatusEffect {
    #[default]
    None,
    ErrorBlink,
    WarningBlink,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeStyle {
    pub fill: ColorRgba,
    pub gradient_to: Option<ColorRgba>,
    pub stroke: ColorRgba,
    pub stroke_width: f32,
    pub opacity: f32,
    pub corner_radius: f32,
    pub shadow_blur: f32,
    pub shadow_elevation: f32,
    pub header_fill: Option<ColorRgba>,
    #[serde(default)]
    pub border_style: BorderStyle,
    #[serde(default)]
    pub border_anim: bool,
    /// Optional 2.5D extrusion depth in world px (0.0 = flat, > 0 = extruded 3D faces).
    #[serde(default)]
    pub depth_25d: f32,
    /// Optional blinking Error / Warning status indicator on the symbol.
    #[serde(default)]
    pub status_effect: NodeStatusEffect,
    /// Vertical elevation above the z=0 ground plane in 3D mode (world px).
    #[serde(default)]
    pub elevation_z: f32,
    /// Extrusion height in 3D mode (0.0 = auto-derived from shape / depth_25d).
    #[serde(default)]
    pub height_3d: f32,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            fill: ColorRgba::WHITE,
            gradient_to: None,
            stroke: ColorRgba::new(0.82, 0.85, 0.90, 1.0),
            stroke_width: 1.5,
            opacity: 1.0,
            corner_radius: 10.0,
            shadow_blur: 14.0,
            shadow_elevation: 4.0,
            header_fill: None,
            border_style: BorderStyle::Solid,
            border_anim: false,
            depth_25d: 0.0,
            status_effect: NodeStatusEffect::None,
            elevation_z: 0.0,
            height_3d: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NodeTextPosition {
    #[default]
    Auto,
    Center,
    Top,
    Bottom,
    Above,
    Below,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub font_family: String,
    pub font_weight: u16,
    pub font_size: f32,
    pub align: TextAlign,
    pub color: ColorRgba,
    pub padding: f32,
    #[serde(default)]
    pub position: NodeTextPosition,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_family: "Inter".to_string(),
            font_weight: 600,
            font_size: 14.0,
            align: TextAlign::Center,
            color: ColorRgba::SLATE_900,
            padding: 12.0,
            position: NodeTextPosition::Auto,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_instance_count() -> u16 {
    1
}

fn default_flow_count() -> u32 {
    1
}

fn default_flow_speed_mul() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FlowDispatchMode {
    /// Fire packets on ALL outgoing edges simultaneously (1-in -> many-out fan-out).
    #[default]
    Broadcast,
    /// Cycle outgoing packets across outgoing edges one by one (load balancer).
    RoundRobin,
}

/// Opt-in linked flow animation rule on a node (off by default).
/// Lets incoming animated edges trigger outgoing edges with configurable IN/OUT ratios,
/// dispatch mode (Broadcast vs RoundRobin), speed syncing/scaling, and hit-effect chaining.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FlowUnit {
    #[default]
    Tps,
    Rps,
    Qps,
    MsgS,
    Mbps,
    Gbps,
    Iops,
    JobsM,
    Users,
}

impl FlowUnit {
    pub const ALL: [FlowUnit; 9] = [
        FlowUnit::Tps,
        FlowUnit::Rps,
        FlowUnit::Qps,
        FlowUnit::MsgS,
        FlowUnit::Mbps,
        FlowUnit::Gbps,
        FlowUnit::Iops,
        FlowUnit::JobsM,
        FlowUnit::Users,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FlowUnit::Tps => "TPS",
            FlowUnit::Rps => "RPS",
            FlowUnit::Qps => "QPS",
            FlowUnit::MsgS => "msg/s",
            FlowUnit::Mbps => "Mbps",
            FlowUnit::Gbps => "Gbps",
            FlowUnit::Iops => "IOPS",
            FlowUnit::JobsM => "jobs/m",
            FlowUnit::Users => "users",
        }
    }

    /// Conversion multiplier to a common base unit for compatible families (e.g. Gbps <-> Mbps).
    pub fn to_base_scale(self) -> f32 {
        match self {
            FlowUnit::Gbps => 1000.0,
            _ => 1.0,
        }
    }

    pub fn family(self) -> u8 {
        match self {
            FlowUnit::Mbps | FlowUnit::Gbps => 1,
            _ => 0,
        }
    }

    /// Converts `value` from `self` into `target` if they are in the same unit family (e.g. Gbps -> Mbps).
    pub fn convert_to(self, value: f32, target: FlowUnit) -> f32 {
        if self == target || self.family() != target.family() {
            value
        } else {
            value * (self.to_base_scale() / target.to_base_scale())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NodeFlowRule {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_flow_count")]
    pub in_count: u32,
    #[serde(default = "default_flow_count")]
    pub out_count: u32,
    #[serde(default)]
    pub dispatch: FlowDispatchMode,
    #[serde(default)]
    pub sync_speed: bool,
    #[serde(default = "default_flow_speed_mul")]
    pub out_speed_multiplier: f32,
    /// Traffic emitted by this symbol in `flow_unit`. `0.0` = pass-through.
    #[serde(default)]
    pub emit_tps: f32,
    /// Maximum capacity per instance in `flow_unit` (`0.0` = unlimited). Multiplied by `node.instance_count`.
    #[serde(default)]
    pub capacity_tps: f32,
    /// Unit label for emit/capacity simulation (TPS, RPS, QPS, msg/s, Mbps, Gbps, IOPS, jobs/m, users).
    #[serde(default)]
    pub flow_unit: FlowUnit,
    /// When incoming traffic exceeds capacity, redirect excess traffic to another connected node if available.
    #[serde(default = "default_true")]
    pub redirect_overflow: bool,
    /// Per-symbol processing / response latency in milliseconds (`0.0` = unset).
    #[serde(default)]
    pub latency_ms: f32,
}

impl Default for NodeFlowRule {
    fn default() -> Self {
        Self {
            enabled: false,
            in_count: 1,
            out_count: 1,
            dispatch: FlowDispatchMode::Broadcast,
            sync_speed: false,
            out_speed_multiplier: 1.0,
            emit_tps: 0.0,
            capacity_tps: 0.0,
            flow_unit: FlowUnit::Tps,
            redirect_overflow: true,
            latency_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PenStyle {
    #[default]
    Ballpoint,
    Marker,
    Highlighter,
    Calligraphy,
    Dashed,
    Dotted,
    Pencil,
}

impl PenStyle {
    pub const ALL: &'static [PenStyle] = &[
        PenStyle::Ballpoint,
        PenStyle::Marker,
        PenStyle::Highlighter,
        PenStyle::Calligraphy,
        PenStyle::Dashed,
        PenStyle::Dotted,
        PenStyle::Pencil,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            PenStyle::Ballpoint => "Pen",
            PenStyle::Marker => "Marker",
            PenStyle::Highlighter => "Highlight",
            PenStyle::Calligraphy => "Callig",
            PenStyle::Dashed => "Dashed",
            PenStyle::Dotted => "Dotted",
            PenStyle::Pencil => "Pencil",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchStroke {
    /// Normalized coordinates `[0.0..1.0, 0.0..1.0]` inside the SketchPad's interior drawing area.
    pub points: Vec<[f32; 2]>,
    /// Optional per-point pressure levels in `[0.05..=1.0]` (same length as `points`; empty = uniform).
    #[serde(default)]
    pub pressures: Vec<f32>,
    pub color: ColorRgba,
    pub width: f32,
    #[serde(default)]
    pub pen_style: PenStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub title: String,
    pub body: String,
    pub bounds: Rect,
    pub rotation_deg: f32,
    pub shape: ShapeKind,
    pub style: NodeStyle,
    pub text_style: TextStyle,
    pub ports: Vec<Port>,
    pub z_index: i32,
    pub locked: bool,
    pub group_id: Option<GroupId>,
    pub parent_id: Option<NodeId>,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub is_section: bool,
    #[serde(default)]
    pub port_density: PortDensity,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub tree_items: Vec<FolderTreeItem>,
    #[serde(default)]
    pub chart_kind: ChartKind,
    #[serde(default)]
    pub chart_points: Vec<ChartDataPoint>,
    #[serde(default)]
    pub timeline_items: Vec<TimelineItem>,
    #[serde(default)]
    pub image_data: Option<Vec<u8>>,
    #[serde(default)]
    pub sketch_strokes: Vec<SketchStroke>,
    /// Reference body `[width, height]` captured when drawing starts so strokes preserve 1:1 aspect ratio on resize/fullscreen.
    #[serde(default)]
    pub sketch_ref_size: [f32; 2],
    #[serde(default)]
    pub custom_layers: Vec<SymbolLayer>,
    #[serde(default)]
    pub icon: Option<SymbolIcon>,
    #[serde(default)]
    pub flow_rule: NodeFlowRule,
    #[serde(default = "default_instance_count")]
    pub instance_count: u16,
}

impl Node {
    pub fn new_react_flow_card(id: NodeId, title: impl Into<String>, bounds: Rect) -> Self {
        let mut node = Self {
            id,
            title: title.into(),
            body: String::new(),
            bounds,
            rotation_deg: 0.0,
            shape: ShapeKind::ReactFlowCard,
            style: NodeStyle::default(),
            text_style: TextStyle::default(),
            ports: Vec::new(),
            z_index: 0,
            locked: false,
            group_id: None,
            parent_id: None,
            visible: true,
            is_section: false,
            port_density: PortDensity::Auto,
            collapsed: false,
            tree_items: Vec::new(),
            chart_kind: ChartKind::Bar,
            chart_points: Vec::new(),
            timeline_items: Vec::new(),
            image_data: None,
            sketch_strokes: Vec::new(),
            sketch_ref_size: [0.0, 0.0],
            custom_layers: Vec::new(),
            icon: None,
            flow_rule: NodeFlowRule::default(),
            instance_count: 1,
        };
        node.rebuild_ports();
        node
    }

    pub fn new_shape(
        id: NodeId,
        title: impl Into<String>,
        bounds: Rect,
        shape: ShapeKind,
    ) -> Self {
        let mut node = Self::new_react_flow_card(id, title, bounds);
        node.is_section = matches!(shape, ShapeKind::Section);
        if matches!(shape, ShapeKind::Section) {
            node.style.fill = ColorRgba::new(0.92, 0.94, 0.98, 0.55);
            node.style.stroke = ColorRgba::new(0.39, 0.45, 0.62, 1.0);
            node.style.border_style = BorderStyle::Dashed;
            node.style.stroke_width = 1.5;
            node.style.corner_radius = 8.0;
        } else if matches!(shape, ShapeKind::FolderTree) {
            node.tree_items = vec![
                FolderTreeItem { label: "src".into(), depth: 0, is_folder: true, expanded: true },
                FolderTreeItem { label: "main.rs".into(), depth: 1, is_folder: false, expanded: false },
                FolderTreeItem { label: "canvas.rs".into(), depth: 1, is_folder: false, expanded: false },
                FolderTreeItem { label: "Cargo.toml".into(), depth: 0, is_folder: false, expanded: false },
            ];
        } else if matches!(shape, ShapeKind::ErTable) {
            node.body = "PK | id | uuid | NOT NULL\nUQ | email | varchar(255) | NOT NULL\nFK | org_id | uuid | -> orgs.id\nIDX | created_at | timestamptz | DESC\n- | status | varchar(32) | 'active'".to_string();
        } else if matches!(shape, ShapeKind::TextBox) {
            node.style.fill = ColorRgba::new(1.0, 1.0, 1.0, 0.0);
            node.style.border_style = BorderStyle::None;
            node.style.stroke_width = 1.5;
            node.style.corner_radius = 6.0;
            node.style.shadow_blur = 0.0;
            node.style.shadow_elevation = 0.0;
            node.text_style.font_size = 15.0;
            node.text_style.font_weight = 500;
            node.text_style.position = NodeTextPosition::Center;
        } else if matches!(shape, ShapeKind::Collapsible) {
            node.body = "Click header chevron to collapse or expand details.".into();
        } else if matches!(shape, ShapeKind::SketchPad) {
            node.style.fill = ColorRgba::new(1.0, 1.0, 1.0, 1.0);
            node.style.stroke = ColorRgba::new(0.76, 0.81, 0.88, 1.0);
            node.style.stroke_width = 1.5;
            node.style.corner_radius = 10.0;
        } else if matches!(shape, ShapeKind::Timeline) {
            node.timeline_items = Self::default_timeline_items();
            node.style.corner_radius = 10.0;
        } else if matches!(shape, ShapeKind::GanttChart) {
            node.timeline_items = Self::default_gantt_items();
            node.style.corner_radius = 10.0;
        } else if matches!(shape, ShapeKind::ChartGraph) {
            node.chart_points = Self::default_chart_points();
            node.style.corner_radius = 10.0;
        }
        node.shape = shape;
        node.rebuild_ports();
        node
    }

    pub fn default_timeline_items() -> Vec<TimelineItem> {
        vec![
            TimelineItem { date: "Q1".into(), title: "Kickoff".into(), detail: "Spec & Scope".into(), progress: 1.0, start: 0.0, span: 0.25, color: None },
            TimelineItem { date: "Q2".into(), title: "Beta".into(), detail: "Core Build".into(), progress: 1.0, start: 0.25, span: 0.25, color: None },
            TimelineItem { date: "Q3".into(), title: "Launch".into(), detail: "GA Release".into(), progress: 0.65, start: 0.50, span: 0.25, color: None },
            TimelineItem { date: "Q4".into(), title: "Scale".into(), detail: "Global Rollout".into(), progress: 0.0, start: 0.75, span: 0.25, color: None },
        ]
    }

    pub fn default_gantt_items() -> Vec<TimelineItem> {
        vec![
            TimelineItem { date: "W1-W2".into(), title: "Discovery".into(), detail: String::new(), progress: 1.0, start: 0.0, span: 0.28, color: None },
            TimelineItem { date: "W2-W4".into(), title: "Architecture".into(), detail: String::new(), progress: 0.85, start: 0.18, span: 0.34, color: None },
            TimelineItem { date: "W4-W7".into(), title: "Core Build".into(), detail: String::new(), progress: 0.45, start: 0.42, span: 0.40, color: None },
            TimelineItem { date: "W7-W8".into(), title: "QA & Launch".into(), detail: String::new(), progress: 0.0, start: 0.74, span: 0.26, color: None },
        ]
    }

    pub fn default_chart_points() -> Vec<ChartDataPoint> {
        vec![
            ChartDataPoint { label: "Q1".into(), value: 42.0, color: None },
            ChartDataPoint { label: "Q2".into(), value: 68.0, color: None },
            ChartDataPoint { label: "Q3".into(), value: 54.0, color: None },
            ChartDataPoint { label: "Q4".into(), value: 89.0, color: None },
            ChartDataPoint { label: "Q5".into(), value: 76.0, color: None },
        ]
    }

    pub fn rebuild_ports(&mut self) {
        let auto_count = |len: f32| -> u8 {
            if len >= 340.0 {
                7
            } else if len >= 220.0 {
                5
            } else if len >= 72.0 {
                3
            } else {
                1
            }
        };
        let horiz_count = match self.port_density {
            PortDensity::Auto => auto_count(self.bounds.width),
            PortDensity::Fixed(n) => n.clamp(1, 7),
        };
        let vert_count = match self.port_density {
            PortDensity::Auto => auto_count(self.bounds.height),
            PortDensity::Fixed(n) => n.clamp(1, 7),
        };
        let base_port = self.id.wrapping_mul(100);
        let mut ports = Vec::with_capacity((horiz_count as usize + vert_count as usize) * 2);
        for (side_idx, (side, dir, prefix, count)) in [
            (PortSide::Top, PortDirection::Input, "top", horiz_count),
            (PortSide::Right, PortDirection::Output, "right", vert_count),
            (PortSide::Bottom, PortDirection::Output, "bottom", horiz_count),
            (PortSide::Left, PortDirection::Input, "left", vert_count),
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..count {
                let t = (i as f32 + 1.0) / (count as f32 + 1.0);
                ports.push(Port {
                    id: base_port.wrapping_add((side_idx as u64) * 16 + (i as u64) + 1),
                    name: format!("{prefix}-{i}"),
                    direction: dir,
                    side,
                    offset: t,
                });
            }
        }
        self.ports = ports;
    }

    pub fn port_position(&self, port_id: PortId) -> Option<Point> {
        self.ports
            .iter()
            .find(|p| p.id == port_id)
            .map(|p| p.world_position(&self.bounds))
    }

    pub fn port_side(&self, port_id: PortId) -> Option<PortSide> {
        self.ports.iter().find(|p| p.id == port_id).map(|p| p.side)
    }

    /// World-space interior drawing area for `ShapeKind::SketchPad`.
    pub fn sketch_pad_body_rect(&self) -> Rect {
        let header_h = (self.bounds.height * 0.14).clamp(22.0, 30.0);
        let pad = 6.0_f32;
        Rect::new(
            self.bounds.x + pad,
            self.bounds.y + header_h + 2.0,
            (self.bounds.width - pad * 2.0).max(8.0),
            (self.bounds.height - header_h - pad - 2.0).max(8.0),
        )
    }

    /// Aspect-preserving centered coordinate frame inside `target` so sketch strokes
    /// never stretch or distort when the SketchPad is resized or opened in fullscreen.
    pub fn sketch_fit_rect(&self, target: Rect) -> Rect {
        let body = self.sketch_pad_body_rect();
        let ref_w = if self.sketch_ref_size[0] > 1.0 {
            self.sketch_ref_size[0]
        } else {
            body.width.max(1.0)
        };
        let ref_h = if self.sketch_ref_size[1] > 1.0 {
            self.sketch_ref_size[1]
        } else {
            body.height.max(1.0)
        };
        let scale = (target.width / ref_w).min(target.height / ref_h);
        let dw = (ref_w * scale).max(1.0);
        let dh = (ref_h * scale).max(1.0);
        Rect::new(
            target.x + (target.width - dw) * 0.5,
            target.y + (target.height - dh) * 0.5,
            dw,
            dh,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeKind {
    Bezier,
    SmoothStep,
    Straight,
    Orthogonal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EdgeAnimation {
    None,
    MarchingAnts {
        speed: f32,
        dash_length: f32,
        gap_length: f32,
        reverse: bool,
    },
    PulseParticles {
        speed: f32,
        particle_count: u32,
        radius: f32,
        color: ColorRgba,
    },
    DataPackets {
        speed: f32,
        packet_count: u32,
        color: ColorRgba,
    },
    NeonBeam {
        speed: f32,
        beam_length: f32,
        color: ColorRgba,
    },
    ErrorPacket {
        speed: f32,
        packet_count: u32,
    },
    WarningIssue {
        speed: f32,
        packet_count: u32,
    },
}

/// Optional visual effect triggered on the target symbol when an animated flow arrives.
/// Disabled (`None`) by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NodeHitEffect {
    #[default]
    None,
    PulseGlow,
    RippleRing,
    Bounce,
    SparkBurst,
    ErrorShake,
    WarningAlert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EdgeArrowStyle {
    #[default]
    OneWay,
    TwoWay,
    None,
    Open,
    Diamond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EdgeLabelPlacement {
    #[default]
    Center,
    Above,
    Below,
    AlongPath,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeLabelStyle {
    pub font_size: f32,
    pub text_color: ColorRgba,
    pub bg_color: ColorRgba,
    pub show_bg: bool,
    pub position: f32,
    pub offset_y: f32,
    #[serde(default)]
    pub placement: EdgeLabelPlacement,
}

impl Default for EdgeLabelStyle {
    fn default() -> Self {
        Self {
            font_size: 11.5,
            text_color: ColorRgba::SLATE_900,
            bg_color: ColorRgba::new(1.0, 1.0, 1.0, 0.94),
            show_bg: true,
            position: 0.5,
            offset_y: 0.0,
            placement: EdgeLabelPlacement::Center,
        }
    }
}

/// Dynamic perimeter anchor anywhere along a node's border.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EdgeAnchor {
    pub side: PortSide,
    /// Normalized position along the side in `[0.08, 0.92]` (`0.5` = center).
    pub offset: f32,
}

impl EdgeAnchor {
    pub fn world_position(&self, bounds: &Rect) -> Point {
        let t = self.offset.clamp(0.08, 0.92);
        match self.side {
            PortSide::Top => Point::new(bounds.x + bounds.width * t, bounds.y),
            PortSide::Right => Point::new(bounds.right(), bounds.y + bounds.height * t),
            PortSide::Bottom => Point::new(bounds.x + bounds.width * t, bounds.bottom()),
            PortSide::Left => Point::new(bounds.x, bounds.y + bounds.height * t),
        }
    }

    /// Project any world point onto the nearest point on `bounds`'s perimeter,
    /// with optional gentle magnetic snap to center (0.5) and quarters (0.25 / 0.75).
    pub fn from_point_on_rect(bounds: &Rect, world_pt: Point, snap_magnetic: bool) -> Self {
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let clamped_x = world_pt.x.clamp(bounds.x, bounds.right());
        let clamped_y = world_pt.y.clamp(bounds.y, bounds.bottom());

        let candidates = [
            (PortSide::Top, (world_pt.y - bounds.y).abs(), (clamped_x - bounds.x) / w),
            (PortSide::Right, (world_pt.x - bounds.right()).abs(), (clamped_y - bounds.y) / h),
            (PortSide::Bottom, (world_pt.y - bounds.bottom()).abs(), (clamped_x - bounds.x) / w),
            (PortSide::Left, (world_pt.x - bounds.x).abs(), (clamped_y - bounds.y) / h),
        ];
        let (side, _, raw_t) = candidates
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((PortSide::Right, 0.0, 0.5));
        let mut t = raw_t.clamp(0.08, 0.92);
        if snap_magnetic {
            if (t - 0.5).abs() <= 0.055 {
                t = 0.5;
            } else if (t - 0.25).abs() <= 0.035 {
                t = 0.25;
            } else if (t - 0.75).abs() <= 0.035 {
                t = 0.75;
            }
        }
        Self { side, offset: t }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: EdgeId,
    pub source_node: NodeId,
    pub source_port: Option<PortId>,
    #[serde(default)]
    pub source_anchor: Option<EdgeAnchor>,
    pub target_node: NodeId,
    pub target_port: Option<PortId>,
    #[serde(default)]
    pub target_anchor: Option<EdgeAnchor>,
    pub waypoints: Vec<Point>,
    pub kind: EdgeKind,
    #[serde(default)]
    pub arrow: EdgeArrowStyle,
    pub label: String,
    #[serde(default)]
    pub label_style: EdgeLabelStyle,
    pub stroke: ColorRgba,
    pub stroke_width: f32,
    #[serde(default)]
    pub line_style: BorderStyle,
    pub animation: EdgeAnimation,
    #[serde(default)]
    pub hit_effect: NodeHitEffect,
    /// Per-edge network / wire latency in milliseconds (`0.0` = unset).
    #[serde(default)]
    pub latency_ms: f32,
    #[serde(default = "default_true")]
    pub visible: bool,
    pub z_index: i32,
}

impl Edge {
    pub fn new_bezier(id: EdgeId, source_node: NodeId, target_node: NodeId) -> Self {
        Self {
            id,
            source_node,
            source_port: None,
            source_anchor: None,
            target_node,
            target_port: None,
            target_anchor: None,
            waypoints: Vec::new(),
            kind: EdgeKind::Bezier,
            arrow: EdgeArrowStyle::OneWay,
            label: String::new(),
            label_style: EdgeLabelStyle::default(),
            stroke: ColorRgba::INDIGO_500,
            stroke_width: 2.0,
            line_style: BorderStyle::Solid,
            animation: EdgeAnimation::None,
            hit_effect: NodeHitEffect::None,
            latency_ms: 0.0,
            visible: true,
            z_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickConnectDirection {
    Up,
    Right,
    Down,
    Left,
}

/// Interactive presentation / story slide step for click-through architecture walkthroughs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryStep {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    /// Highlighted nodes in this step (empty = overview of all nodes).
    #[serde(default)]
    pub focus_nodes: Vec<NodeId>,
    /// Explicitly highlighted edges in this step (if empty and `focus_nodes` is non-empty, edges touching focused nodes are highlighted).
    #[serde(default)]
    pub focus_edges: Vec<EdgeId>,
    /// Dim non-focused nodes and edges so the audience focuses on the active flow.
    #[serde(default = "default_true")]
    pub dim_others: bool,
    /// Optional saved camera pan; if `None`, auto-frames `focus_nodes`.
    #[serde(default)]
    pub camera_pan: Option<Point>,
    /// Optional saved camera zoom; if `None`, auto-frames `focus_nodes`.
    #[serde(default)]
    pub camera_zoom: Option<f32>,
    /// Optional 3D view override for this step.
    #[serde(default)]
    pub camera_3d: Option<bool>,
}

/// Per-node visual, label, visibility, and simulation overrides for a Diagram Scenario.
/// Structural geometry (`bounds`, `shape`, `icon`, `ports`, `z_index`) always stays on Base
/// so updating the shared diagram layout updates every scenario automatically.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ScenarioNodeDelta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<ColorRgba>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<ColorRgba>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_effect: Option<NodeStatusEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_rule: Option<NodeFlowRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_count: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_style: Option<TextStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_kind: Option<ChartKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_points: Option<Vec<ChartDataPoint>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline_items: Option<Vec<TimelineItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Rect>,
}

impl ScenarioNodeDelta {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.body.is_none()
            && self.visible.is_none()
            && self.fill.is_none()
            && self.stroke.is_none()
            && self.opacity.is_none()
            && self.status_effect.is_none()
            && self.flow_rule.is_none()
            && self.instance_count.is_none()
            && self.text_style.is_none()
            && self.chart_kind.is_none()
            && self.chart_points.is_none()
            && self.timeline_items.is_none()
            && self.bounds.is_none()
    }
}

/// Per-edge label, style, animation, and latency overrides for a Diagram Scenario.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ScenarioEdgeDelta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_style: Option<EdgeLabelStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<ColorRgba>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<EdgeAnimation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_effect: Option<NodeHitEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow: Option<EdgeArrowStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
}

impl ScenarioEdgeDelta {
    pub fn is_empty(&self) -> bool {
        self.label.is_none()
            && self.label_style.is_none()
            && self.stroke.is_none()
            && self.stroke_width.is_none()
            && self.animation.is_none()
            && self.hit_effect.is_none()
            && self.line_style.is_none()
            && self.arrow.is_none()
            && self.latency_ms.is_none()
            && self.visible.is_none()
    }
}

/// Named scenario/variant overlay on top of a single shared Base diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramScenario {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<ColorRgba>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub node_deltas: std::collections::BTreeMap<u64, ScenarioNodeDelta>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub edge_deltas: std::collections::BTreeMap<u64, ScenarioEdgeDelta>,
}

/// An independent Scenario Boundary owned by a specific Section `NodeId`.
/// Multiple boundaries can coexist on a page (as siblings OR nested inside one another).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioScope {
    pub scope_node: NodeId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<DiagramScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_scenario_id: Option<String>,
    #[serde(skip)]
    base_nodes: std::collections::HashMap<u64, ScenarioNodeBaseSnapshot>,
    #[serde(skip)]
    base_edges: std::collections::HashMap<u64, ScenarioEdgeBaseSnapshot>,
}

impl ScenarioScope {
    pub fn new(scope_node: NodeId) -> Self {
        Self {
            scope_node,
            scenarios: Vec::new(),
            active_scenario_id: None,
            base_nodes: std::collections::HashMap::new(),
            base_edges: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ScenarioNodeBaseSnapshot {
    title: String,
    body: String,
    visible: bool,
    fill: ColorRgba,
    stroke: ColorRgba,
    opacity: f32,
    status_effect: NodeStatusEffect,
    flow_rule: NodeFlowRule,
    instance_count: u16,
    text_style: TextStyle,
    chart_kind: ChartKind,
    chart_points: Vec<ChartDataPoint>,
    timeline_items: Vec<TimelineItem>,
    bounds: Rect,
}

#[derive(Debug, Clone, PartialEq)]
struct ScenarioEdgeBaseSnapshot {
    label: String,
    label_style: EdgeLabelStyle,
    stroke: ColorRgba,
    stroke_width: f32,
    animation: EdgeAnimation,
    hit_effect: NodeHitEffect,
    line_style: BorderStyle,
    arrow: EdgeArrowStyle,
    latency_ms: f32,
    visible: bool,
}

/// Scene graph storing nodes, edges, and R-Tree spatial indices.
#[derive(Debug, Clone, Default)]
pub struct SceneGraph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    pub story_steps: Vec<StoryStep>,
    /// Independent (sibling or nested) Scenario Boundaries owned by Section nodes.
    pub scenario_scopes: Vec<ScenarioScope>,
    /// Nodes/edges newly created while a scenario is active outside any zone, so if they are
    /// dragged into an active Scenario Boundary they stay isolated to that scenario.
    scenario_created_nodes: std::collections::HashSet<NodeId>,
    scenario_created_edges: std::collections::HashSet<EdgeId>,
    node_index: std::collections::HashMap<NodeId, usize>,
    edge_index: std::collections::HashMap<EdgeId, usize>,
    node_edges: std::collections::HashMap<NodeId, Vec<EdgeId>>,
    node_rtree: RTree<NodeId>,
    edge_rtree: RTree<EdgeId>,
    next_id: u64,
}

impl SceneGraph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            story_steps: Vec::new(),
            scenario_scopes: Vec::new(),
            scenario_created_nodes: std::collections::HashSet::new(),
            scenario_created_edges: std::collections::HashSet::new(),
            node_index: std::collections::HashMap::new(),
            edge_index: std::collections::HashMap::new(),
            node_edges: std::collections::HashMap::new(),
            node_rtree: RTree::new(16),
            edge_rtree: RTree::new(16),
            next_id: 1,
        }
    }

    pub fn is_scenario_boundary(&self, sec_id: NodeId) -> bool {
        self.scenario_scopes.iter().any(|s| s.scope_node == sec_id)
    }

    pub fn scenario_scope(&self, sec_id: NodeId) -> Option<&ScenarioScope> {
        self.scenario_scopes.iter().find(|s| s.scope_node == sec_id)
    }

    pub fn scenario_scope_mut(&mut self, sec_id: NodeId) -> Option<&mut ScenarioScope> {
        self.scenario_scopes.iter_mut().find(|s| s.scope_node == sec_id)
    }

    /// Returns the innermost (smallest-area) Scenario Boundary Section containing `node_id`.
    /// A Scenario Boundary Section is never its own owner, but CAN be owned by an enclosing outer boundary!
    pub fn owner_scenario_scope_for_node(&self, node_id: NodeId) -> Option<NodeId> {
        let node = self.get_node(node_id)?;
        let c = node.bounds.center();
        let mut best: Option<(f32, NodeId)> = None;
        for sc in &self.scenario_scopes {
            if sc.scope_node == node_id {
                continue;
            }
            if let Some(sec) = self.get_node(sc.scope_node) {
                let b = sec.bounds;
                if c.x >= b.x - 2.0
                    && c.x <= b.x + b.width + 2.0
                    && c.y >= b.y - 2.0
                    && c.y <= b.y + b.height + 2.0
                {
                    let area = (b.width * b.height).max(0.0);
                    if best.is_none_or(|(ba, _)| area < ba) {
                        best = Some((area, sc.scope_node));
                    }
                }
            }
        }
        best.map(|(_, id)| id)
    }

    /// Returns the innermost Scenario Boundary owning `edge_id` (based on its endpoints).
    pub fn owner_scenario_scope_for_edge(&self, edge_id: EdgeId) -> Option<NodeId> {
        let edge = self.get_edge(edge_id)?;
        let o1 = self.owner_scenario_scope_for_node(edge.source_node);
        let o2 = self.owner_scenario_scope_for_node(edge.target_node);
        match (o1, o2) {
            (Some(a), Some(b)) if a == b => Some(a),
            (Some(a), Some(b)) => {
                let area_a = self.get_node(a).map(|n| n.bounds.width * n.bounds.height).unwrap_or(f32::INFINITY);
                let area_b = self.get_node(b).map(|n| n.bounds.width * n.bounds.height).unwrap_or(f32::INFINITY);
                Some(if area_a <= area_b { a } else { b })
            }
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    /// Returns true if `node_id` lies inside ANY user-defined Scenario Boundary section.
    pub fn node_in_scenario_scope(&self, node_id: NodeId) -> bool {
        self.owner_scenario_scope_for_node(node_id).is_some()
    }

    /// Returns true if an edge and both of its endpoints are currently visible.
    pub fn is_edge_visible(&self, edge: &Edge) -> bool {
        edge.visible
            && self.get_node(edge.source_node).is_some_and(|n| n.visible)
            && self.get_node(edge.target_node).is_some_and(|n| n.visible)
    }

    fn snapshot_node(node: &Node) -> ScenarioNodeBaseSnapshot {
        ScenarioNodeBaseSnapshot {
            title: node.title.clone(),
            body: node.body.clone(),
            visible: node.visible,
            fill: node.style.fill,
            stroke: node.style.stroke,
            opacity: node.style.opacity,
            status_effect: node.style.status_effect,
            flow_rule: node.flow_rule.clone(),
            instance_count: node.instance_count,
            text_style: node.text_style.clone(),
            chart_kind: node.chart_kind,
            chart_points: node.chart_points.clone(),
            timeline_items: node.timeline_items.clone(),
            bounds: node.bounds,
        }
    }

    fn snapshot_edge(edge: &Edge) -> ScenarioEdgeBaseSnapshot {
        ScenarioEdgeBaseSnapshot {
            label: edge.label.clone(),
            label_style: edge.label_style.clone(),
            stroke: edge.stroke,
            stroke_width: edge.stroke_width,
            animation: edge.animation.clone(),
            hit_effect: edge.hit_effect,
            line_style: edge.line_style,
            arrow: edge.arrow,
            latency_ms: edge.latency_ms,
            visible: edge.visible,
        }
    }

    fn ensure_scenario_base_snapshot_for_node(&mut self, sec_id: NodeId, id: NodeId) {
        let needs = self
            .scenario_scope(sec_id)
            .is_some_and(|sc| sc.active_scenario_id.is_some() && !sc.base_nodes.contains_key(&id));
        if !needs {
            return;
        }
        if let Some(snap) = self.get_node(id).map(Self::snapshot_node) {
            if let Some(sc) = self.scenario_scope_mut(sec_id) {
                sc.base_nodes.insert(id, snap);
            }
        }
    }

    fn ensure_scenario_base_snapshot_for_edge(&mut self, sec_id: NodeId, id: EdgeId) {
        let needs = self
            .scenario_scope(sec_id)
            .is_some_and(|sc| sc.active_scenario_id.is_some() && !sc.base_edges.contains_key(&id));
        if !needs {
            return;
        }
        if let Some(snap) = self.get_edge(id).map(Self::snapshot_edge) {
            if let Some(sc) = self.scenario_scope_mut(sec_id) {
                sc.base_edges.insert(id, snap);
            }
        }
    }

    /// Delete a node permanently when in Base (or outside any active Scenario Boundary),
    /// or soft-hide it ONLY in its owning Scenario Boundary's active scenario.
    pub fn delete_node_respecting_scenario(&mut self, id: NodeId) -> bool {
        if let Some(owner_sec) = self.owner_scenario_scope_for_node(id) {
            let is_active = self
                .scenario_scope(owner_sec)
                .is_some_and(|sc| sc.active_scenario_id.is_some());
            if is_active {
                self.ensure_scenario_base_snapshot_for_node(owner_sec, id);
                if let Some(n) = self.get_node_mut(id) {
                    n.visible = false;
                    return true;
                }
                return false;
            }
        }
        if self.is_scenario_boundary(id) {
            self.disable_scenario_boundary(id);
        }
        self.remove_node(id).is_some()
    }

    /// Delete an edge permanently when in Base (or outside any active Scenario Boundary),
    /// or soft-hide it ONLY in its owning Scenario Boundary's active scenario.
    pub fn delete_edge_respecting_scenario(&mut self, id: EdgeId) -> bool {
        if let Some(owner_sec) = self.owner_scenario_scope_for_edge(id) {
            let is_active = self
                .scenario_scope(owner_sec)
                .is_some_and(|sc| sc.active_scenario_id.is_some());
            if is_active {
                self.ensure_scenario_base_snapshot_for_edge(owner_sec, id);
                if let Some(e) = self.get_edge_mut(id) {
                    e.visible = false;
                    return true;
                }
                return false;
            }
        }
        self.remove_edge(id).is_some()
    }

    /// Enable a Section node as an independent (or nested) Scenario Boundary.
    pub fn enable_scenario_boundary(&mut self, sec_id: NodeId) {
        if !self.is_scenario_boundary(sec_id) {
            self.scenario_scopes.push(ScenarioScope::new(sec_id));
        }
    }

    /// Disable a specific Scenario Boundary (restoring its Base values first).
    pub fn disable_scenario_boundary(&mut self, sec_id: NodeId) {
        self.switch_scope_scenario(sec_id, None);
        self.scenario_scopes.retain(|s| s.scope_node != sec_id);
    }

    /// Commit any live edits made while viewing `sec_id`'s active scenario into its delta map
    /// and restore Base values in-place for `sec_id`'s owned nodes & edges.
    fn commit_scope_scenario_and_restore_base(&mut self, sec_id: NodeId) {
        let Some(sc_idx) = self.scenario_scopes.iter().position(|s| s.scope_node == sec_id) else {
            return;
        };
        let Some(active_id) = self.scenario_scopes[sc_idx].active_scenario_id.take() else {
            self.scenario_scopes[sc_idx].base_nodes.clear();
            self.scenario_scopes[sc_idx].base_edges.clear();
            return;
        };
        let in_scope_nodes: std::collections::HashSet<NodeId> = self
            .nodes
            .iter()
            .filter(|n| self.owner_scenario_scope_for_node(n.id) == Some(sec_id))
            .map(|n| n.id)
            .collect();
        let in_scope_edges: std::collections::HashSet<EdgeId> = self
            .edges
            .iter()
            .filter(|e| self.owner_scenario_scope_for_edge(e.id) == Some(sec_id))
            .map(|e| e.id)
            .collect();
        let base_nodes = std::mem::take(&mut self.scenario_scopes[sc_idx].base_nodes);
        let base_edges = std::mem::take(&mut self.scenario_scopes[sc_idx].base_edges);

        let mut node_deltas = std::collections::BTreeMap::new();
        for node in &mut self.nodes {
            if let Some(base) = base_nodes.get(&node.id) {
                let mut d = ScenarioNodeDelta::default();
                if node.title != base.title {
                    d.title = Some(node.title.clone());
                    node.title = base.title.clone();
                }
                if node.body != base.body {
                    d.body = Some(node.body.clone());
                    node.body = base.body.clone();
                }
                if node.visible != base.visible {
                    d.visible = Some(node.visible);
                    node.visible = base.visible;
                }
                if node.style.fill != base.fill {
                    d.fill = Some(node.style.fill);
                    node.style.fill = base.fill;
                }
                if node.style.stroke != base.stroke {
                    d.stroke = Some(node.style.stroke);
                    node.style.stroke = base.stroke;
                }
                if (node.style.opacity - base.opacity).abs() > 1e-4 {
                    d.opacity = Some(node.style.opacity);
                    node.style.opacity = base.opacity;
                }
                if node.style.status_effect != base.status_effect {
                    d.status_effect = Some(node.style.status_effect);
                    node.style.status_effect = base.status_effect;
                }
                if node.flow_rule != base.flow_rule {
                    d.flow_rule = Some(node.flow_rule.clone());
                    node.flow_rule = base.flow_rule.clone();
                }
                if node.instance_count != base.instance_count {
                    d.instance_count = Some(node.instance_count);
                    node.instance_count = base.instance_count;
                }
                if node.text_style != base.text_style {
                    d.text_style = Some(node.text_style.clone());
                    node.text_style = base.text_style.clone();
                }
                if node.chart_kind != base.chart_kind {
                    d.chart_kind = Some(node.chart_kind);
                    node.chart_kind = base.chart_kind;
                }
                if node.chart_points != base.chart_points {
                    d.chart_points = Some(node.chart_points.clone());
                    node.chart_points = base.chart_points.clone();
                }
                if node.timeline_items != base.timeline_items {
                    d.timeline_items = Some(node.timeline_items.clone());
                    node.timeline_items = base.timeline_items.clone();
                }
                if (node.bounds.x - base.bounds.x).abs() > 0.5
                    || (node.bounds.y - base.bounds.y).abs() > 0.5
                    || (node.bounds.width - base.bounds.width).abs() > 0.5
                    || (node.bounds.height - base.bounds.height).abs() > 0.5
                {
                    d.bounds = Some(node.bounds);
                    node.bounds = base.bounds;
                    self.node_rtree.upsert(node.id, node.bounds);
                }
                if !d.is_empty() {
                    node_deltas.insert(node.id, d);
                }
            } else if in_scope_nodes.contains(&node.id)
                && self.scenario_created_nodes.remove(&node.id)
            {
                // Node was newly created while a scenario was active (e.g. via Palette click outside)
                // and then dragged into this Scenario Boundary: isolate it to this scenario only.
                if node.visible {
                    let mut d = ScenarioNodeDelta::default();
                    d.visible = Some(true);
                    node_deltas.insert(node.id, d);
                    node.visible = false;
                }
            }
        }
        let mut edge_deltas = std::collections::BTreeMap::new();
        for edge in &mut self.edges {
            if let Some(base) = base_edges.get(&edge.id) {
                let mut d = ScenarioEdgeDelta::default();
                if edge.label != base.label {
                    d.label = Some(edge.label.clone());
                    edge.label = base.label.clone();
                }
                if edge.label_style != base.label_style {
                    d.label_style = Some(edge.label_style.clone());
                    edge.label_style = base.label_style.clone();
                }
                if edge.stroke != base.stroke {
                    d.stroke = Some(edge.stroke);
                    edge.stroke = base.stroke;
                }
                if (edge.stroke_width - base.stroke_width).abs() > 1e-4 {
                    d.stroke_width = Some(edge.stroke_width);
                    edge.stroke_width = base.stroke_width;
                }
                if edge.animation != base.animation {
                    d.animation = Some(edge.animation.clone());
                    edge.animation = base.animation.clone();
                }
                if edge.hit_effect != base.hit_effect {
                    d.hit_effect = Some(edge.hit_effect);
                    edge.hit_effect = base.hit_effect;
                }
                if edge.line_style != base.line_style {
                    d.line_style = Some(edge.line_style);
                    edge.line_style = base.line_style;
                }
                if edge.arrow != base.arrow {
                    d.arrow = Some(edge.arrow);
                    edge.arrow = base.arrow;
                }
                if (edge.latency_ms - base.latency_ms).abs() > 1e-4 {
                    d.latency_ms = Some(edge.latency_ms);
                    edge.latency_ms = base.latency_ms;
                }
                if edge.visible != base.visible {
                    d.visible = Some(edge.visible);
                    edge.visible = base.visible;
                }
                if !d.is_empty() {
                    edge_deltas.insert(edge.id, d);
                }
            } else if in_scope_edges.contains(&edge.id)
                && self.scenario_created_edges.remove(&edge.id)
            {
                if edge.visible {
                    let mut d = ScenarioEdgeDelta::default();
                    d.visible = Some(true);
                    edge_deltas.insert(edge.id, d);
                    edge.visible = false;
                }
            }
        }
        if let Some(sc) = self.scenario_scopes[sc_idx]
            .scenarios
            .iter_mut()
            .find(|s| s.id == active_id)
        {
            sc.node_deltas = node_deltas;
            sc.edge_deltas = edge_deltas;
        }
        if !self.scenario_scopes.iter().any(|s| s.active_scenario_id.is_some()) {
            self.scenario_created_nodes.clear();
            self.scenario_created_edges.clear();
        }
    }

    /// Switch a specific Scenario Boundary `sec_id` to `None` (Base) or `Some(scenario_id)`.
    pub fn switch_scope_scenario(&mut self, sec_id: NodeId, target_id: Option<&str>) {
        let Some(sc_idx) = self.scenario_scopes.iter().position(|s| s.scope_node == sec_id) else {
            return;
        };
        if self.scenario_scopes[sc_idx].active_scenario_id.as_deref() == target_id {
            return;
        }
        self.commit_scope_scenario_and_restore_base(sec_id);
        let Some(next_id) = target_id else {
            return;
        };
        let Some(sc_idx) = self.scenario_scopes.iter().position(|s| s.scope_node == sec_id) else {
            return;
        };
        let Some(sc) = self.scenario_scopes[sc_idx]
            .scenarios
            .iter()
            .find(|s| s.id == next_id)
            .cloned()
        else {
            return;
        };

        let in_scope_nodes: std::collections::HashSet<NodeId> = self
            .nodes
            .iter()
            .filter(|n| self.owner_scenario_scope_for_node(n.id) == Some(sec_id))
            .map(|n| n.id)
            .collect();
        let in_scope_edges: std::collections::HashSet<EdgeId> = self
            .edges
            .iter()
            .filter(|e| self.owner_scenario_scope_for_edge(e.id) == Some(sec_id))
            .map(|e| e.id)
            .collect();

        let mut base_nodes = std::collections::HashMap::new();
        for node in &self.nodes {
            if in_scope_nodes.contains(&node.id) {
                base_nodes.insert(node.id, Self::snapshot_node(node));
            }
        }
        let mut base_edges = std::collections::HashMap::new();
        for edge in &self.edges {
            if in_scope_edges.contains(&edge.id) {
                base_edges.insert(edge.id, Self::snapshot_edge(edge));
            }
        }
        for node in &mut self.nodes {
            if !in_scope_nodes.contains(&node.id) {
                continue;
            }
            if let Some(d) = sc.node_deltas.get(&node.id) {
                if let Some(ref t) = d.title {
                    node.title = t.clone();
                }
                if let Some(ref b) = d.body {
                    node.body = b.clone();
                }
                if let Some(v) = d.visible {
                    node.visible = v;
                }
                if let Some(c) = d.fill {
                    node.style.fill = c;
                }
                if let Some(c) = d.stroke {
                    node.style.stroke = c;
                }
                if let Some(o) = d.opacity {
                    node.style.opacity = o;
                }
                if let Some(se) = d.status_effect {
                    node.style.status_effect = se;
                }
                if let Some(ref fr) = d.flow_rule {
                    node.flow_rule = fr.clone();
                }
                if let Some(ic) = d.instance_count {
                    node.instance_count = ic;
                }
                if let Some(ref ts) = d.text_style {
                    node.text_style = ts.clone();
                }
                if let Some(ck) = d.chart_kind {
                    node.chart_kind = ck;
                }
                if let Some(ref cp) = d.chart_points {
                    node.chart_points = cp.clone();
                }
                if let Some(ref ti) = d.timeline_items {
                    node.timeline_items = ti.clone();
                }
                if let Some(b) = d.bounds {
                    node.bounds = b;
                    self.node_rtree.upsert(node.id, node.bounds);
                }
            }
        }
        for edge in &mut self.edges {
            if !in_scope_edges.contains(&edge.id) {
                continue;
            }
            if let Some(d) = sc.edge_deltas.get(&edge.id) {
                if let Some(ref l) = d.label {
                    edge.label = l.clone();
                }
                if let Some(ref ls) = d.label_style {
                    edge.label_style = ls.clone();
                }
                if let Some(c) = d.stroke {
                    edge.stroke = c;
                }
                if let Some(sw) = d.stroke_width {
                    edge.stroke_width = sw;
                }
                if let Some(ref a) = d.animation {
                    edge.animation = a.clone();
                }
                if let Some(he) = d.hit_effect {
                    edge.hit_effect = he;
                }
                if let Some(ls) = d.line_style {
                    edge.line_style = ls;
                }
                if let Some(arr) = d.arrow {
                    edge.arrow = arr;
                }
                if let Some(ms) = d.latency_ms {
                    edge.latency_ms = ms;
                }
                if let Some(v) = d.visible {
                    edge.visible = v;
                }
            }
        }
        let scope = &mut self.scenario_scopes[sc_idx];
        scope.base_nodes = base_nodes;
        scope.base_edges = base_edges;
        scope.active_scenario_id = Some(next_id.to_string());
    }

    /// Create a new scenario inside `sec_id` (fresh from Base or duplicating its current scenario) and switch to it.
    pub fn create_scope_scenario(
        &mut self,
        sec_id: NodeId,
        name: impl Into<String>,
        duplicate_current: bool,
    ) -> String {
        self.enable_scenario_boundary(sec_id);
        let prev_id = self
            .scenario_scope(sec_id)
            .and_then(|s| s.active_scenario_id.clone());
        self.commit_scope_scenario_and_restore_base(sec_id);
        let Some(scope) = self.scenario_scope_mut(sec_id) else {
            return String::new();
        };
        let mut n = scope.scenarios.len() + 1;
        let mut id = format!("scn_{sec_id}_{n}");
        while scope.scenarios.iter().any(|s| s.id == id) {
            n += 1;
            id = format!("scn_{sec_id}_{n}");
        }
        let (node_deltas, edge_deltas) = if duplicate_current {
            prev_id
                .as_deref()
                .and_then(|pid| scope.scenarios.iter().find(|s| s.id == pid))
                .map(|s| (s.node_deltas.clone(), s.edge_deltas.clone()))
                .unwrap_or_default()
        } else {
            Default::default()
        };
        let palette = [
            ColorRgba::new(0.49, 0.23, 0.93, 1.0),
            ColorRgba::new(0.86, 0.15, 0.15, 1.0),
            ColorRgba::new(0.85, 0.47, 0.02, 1.0),
            ColorRgba::new(0.02, 0.59, 0.41, 1.0),
            ColorRgba::new(0.01, 0.52, 0.78, 1.0),
        ];
        let accent = Some(palette[scope.scenarios.len() % palette.len()]);
        scope.scenarios.push(DiagramScenario {
            id: id.clone(),
            name: name.into(),
            accent,
            node_deltas,
            edge_deltas,
        });
        self.switch_scope_scenario(sec_id, Some(&id));
        id
    }

    pub fn delete_scope_scenario(&mut self, sec_id: NodeId, scenario_id: &str) {
        if self
            .scenario_scope(sec_id)
            .and_then(|s| s.active_scenario_id.as_deref())
            == Some(scenario_id)
        {
            self.switch_scope_scenario(sec_id, None);
        }
        if let Some(scope) = self.scenario_scope_mut(sec_id) {
            scope.scenarios.retain(|s| s.id != scenario_id);
        }
    }

    pub fn is_node_overridden_in_scenario(&self, node_id: NodeId) -> bool {
        let Some(sec_id) = self.owner_scenario_scope_for_node(node_id) else {
            return false;
        };
        let Some(scope) = self.scenario_scope(sec_id) else {
            return false;
        };
        if scope.active_scenario_id.is_none() {
            return false;
        }
        let Some(base) = scope.base_nodes.get(&node_id) else {
            return false;
        };
        let Some(node) = self.get_node(node_id) else {
            return false;
        };
        node.title != base.title
            || node.body != base.body
            || node.visible != base.visible
            || node.style.fill != base.fill
            || node.style.stroke != base.stroke
            || (node.style.opacity - base.opacity).abs() > 1e-4
            || node.style.status_effect != base.status_effect
            || node.flow_rule != base.flow_rule
            || node.instance_count != base.instance_count
            || node.text_style != base.text_style
            || node.chart_kind != base.chart_kind
            || node.chart_points != base.chart_points
            || node.timeline_items != base.timeline_items
            || (node.bounds.x - base.bounds.x).abs() > 0.5
            || (node.bounds.y - base.bounds.y).abs() > 0.5
            || (node.bounds.width - base.bounds.width).abs() > 0.5
            || (node.bounds.height - base.bounds.height).abs() > 0.5
    }

    pub fn is_edge_overridden_in_scenario(&self, edge_id: EdgeId) -> bool {
        let Some(sec_id) = self.owner_scenario_scope_for_edge(edge_id) else {
            return false;
        };
        let Some(scope) = self.scenario_scope(sec_id) else {
            return false;
        };
        if scope.active_scenario_id.is_none() {
            return false;
        }
        let Some(base) = scope.base_edges.get(&edge_id) else {
            return false;
        };
        let Some(edge) = self.get_edge(edge_id) else {
            return false;
        };
        edge.label != base.label
            || edge.label_style != base.label_style
            || edge.stroke != base.stroke
            || (edge.stroke_width - base.stroke_width).abs() > 1e-4
            || edge.animation != base.animation
            || edge.hit_effect != base.hit_effect
            || edge.line_style != base.line_style
            || edge.arrow != base.arrow
            || (edge.latency_ms - base.latency_ms).abs() > 1e-4
            || edge.visible != base.visible
    }

    pub fn reset_node_to_base(&mut self, node_id: NodeId) -> bool {
        let Some(sec_id) = self.owner_scenario_scope_for_node(node_id) else {
            return false;
        };
        let Some(base) = self
            .scenario_scope(sec_id)
            .and_then(|sc| sc.base_nodes.get(&node_id).cloned())
        else {
            return false;
        };
        if let Some(node) = self.get_node_mut(node_id) {
            node.title = base.title;
            node.body = base.body;
            node.visible = base.visible;
            node.style.fill = base.fill;
            node.style.stroke = base.stroke;
            node.style.opacity = base.opacity;
            node.style.status_effect = base.status_effect;
            node.flow_rule = base.flow_rule;
            node.instance_count = base.instance_count;
            node.text_style = base.text_style;
            node.chart_kind = base.chart_kind;
            node.chart_points = base.chart_points;
            node.timeline_items = base.timeline_items;
            node.bounds = base.bounds;
            self.node_rtree.upsert(node_id, base.bounds);
            if let Some(scope) = self.scenario_scope_mut(sec_id) {
                if let Some(ref aid) = scope.active_scenario_id {
                    if let Some(sc) = scope.scenarios.iter_mut().find(|s| s.id == *aid) {
                        sc.node_deltas.remove(&node_id);
                    }
                }
            }
            return true;
        }
        false
    }

    pub fn reset_edge_to_base(&mut self, edge_id: EdgeId) -> bool {
        let Some(sec_id) = self.owner_scenario_scope_for_edge(edge_id) else {
            return false;
        };
        let Some(base) = self
            .scenario_scope(sec_id)
            .and_then(|sc| sc.base_edges.get(&edge_id).cloned())
        else {
            return false;
        };
        if let Some(edge) = self.get_edge_mut(edge_id) {
            edge.label = base.label;
            edge.label_style = base.label_style;
            edge.stroke = base.stroke;
            edge.stroke_width = base.stroke_width;
            edge.animation = base.animation;
            edge.hit_effect = base.hit_effect;
            edge.line_style = base.line_style;
            edge.arrow = base.arrow;
            edge.latency_ms = base.latency_ms;
            edge.visible = base.visible;
            if let Some(scope) = self.scenario_scope_mut(sec_id) {
                if let Some(ref aid) = scope.active_scenario_id {
                    if let Some(sc) = scope.scenarios.iter_mut().find(|s| s.id == *aid) {
                        sc.edge_deltas.remove(&edge_id);
                    }
                }
            }
            return true;
        }
        false
    }

    /// Return a clone with Base nodes/edges restored across ALL scenario scopes and active deltas committed
    /// (preserving each scope's `active_scenario_id` metadata for serialization).
    pub fn canonical_base_clone(&self) -> SceneGraph {
        let mut cloned = self.clone();
        let saved: Vec<(NodeId, Option<String>)> = cloned
            .scenario_scopes
            .iter()
            .map(|s| (s.scope_node, s.active_scenario_id.clone()))
            .collect();
        // Commit innermost-first (smallest area first) so nested sections restore cleanly
        let mut order: Vec<(f32, NodeId)> = cloned
            .scenario_scopes
            .iter()
            .map(|s| {
                let area = cloned
                    .get_node(s.scope_node)
                    .map(|n| n.bounds.width * n.bounds.height)
                    .unwrap_or(f32::INFINITY);
                (area, s.scope_node)
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, sec_id) in order {
            cloned.commit_scope_scenario_and_restore_base(sec_id);
        }
        for (sec_id, active_id) in saved {
            if let Some(sc) = cloned.scenario_scope_mut(sec_id) {
                sc.active_scenario_id = active_id;
            }
        }
        cloned
    }

    /// Return a materialized clone with a specific scenario ID activated (`None` = all Base).
    pub fn materialized_for_scenario(&self, scenario_id: Option<&str>) -> SceneGraph {
        self.materialized_for_scenarios(scenario_id, &std::collections::BTreeMap::new())
    }

    /// Return a materialized clone with per-zone scenario selections (or a legacy single scenario ID).
    /// Applies scopes from outermost (largest area) to innermost so nested scenarios compose cleanly.
    pub fn materialized_for_scenarios(
        &self,
        legacy_scenario_id: Option<&str>,
        selections: &std::collections::BTreeMap<NodeId, String>,
    ) -> SceneGraph {
        let mut base = self.canonical_base_clone();
        for sc in &mut base.scenario_scopes {
            sc.active_scenario_id = None;
        }
        // Order scopes outermost -> innermost by section area so nested zones override outer zones.
        let mut ordered: Vec<(NodeId, f32)> = base
            .scenario_scopes
            .iter()
            .map(|sc| {
                let area = base
                    .get_node(sc.scope_node)
                    .map(|n| n.bounds.width * n.bounds.height)
                    .unwrap_or(0.0);
                (sc.scope_node, area)
            })
            .collect();
        ordered.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        if !selections.is_empty() {
            for (sec_id, _) in ordered {
                if let Some(target) = selections.get(&sec_id) {
                    if base
                        .scenario_scope(sec_id)
                        .is_some_and(|s| s.scenarios.iter().any(|sc| sc.id == *target))
                    {
                        base.switch_scope_scenario(sec_id, Some(target.as_str()));
                    }
                }
            }
        } else if let Some(target) = legacy_scenario_id {
            if let Some(sec_id) = base
                .scenario_scopes
                .iter()
                .find(|s| s.scenarios.iter().any(|sc| sc.id == target))
                .map(|s| s.scope_node)
            {
                base.switch_scope_scenario(sec_id, Some(target));
            }
        }
        base
    }

    pub fn allocate_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id.saturating_add(1);
        id
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    pub fn get_node(&self, id: NodeId) -> Option<&Node> {
        self.node_index
            .get(&id)
            .and_then(|&idx| self.nodes.get(idx))
            .filter(|n| n.id == id)
            .or_else(|| self.nodes.iter().find(|n| n.id == id))
    }

    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        if let Some(&idx) = self.node_index.get(&id) {
            if self.nodes.get(idx).is_some_and(|n| n.id == id) {
                return self.nodes.get_mut(idx);
            }
        }
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn get_edge(&self, id: EdgeId) -> Option<&Edge> {
        self.edge_index
            .get(&id)
            .and_then(|&idx| self.edges.get(idx))
            .filter(|e| e.id == id)
            .or_else(|| self.edges.iter().find(|e| e.id == id))
    }

    pub fn get_edge_mut(&mut self, id: EdgeId) -> Option<&mut Edge> {
        if let Some(&idx) = self.edge_index.get(&id) {
            if self.edges.get(idx).is_some_and(|e| e.id == id) {
                return self.edges.get_mut(idx);
            }
        }
        self.edges.iter_mut().find(|e| e.id == id)
    }

    pub fn insert_node(&mut self, node: Node) {
        self.next_id = self.next_id.max(node.id.saturating_add(1));
        self.node_rtree.upsert(node.id, node.bounds);
        // Find innermost enclosing Scenario Boundary for this node's drop bounds
        let c = node.bounds.center();
        let mut best_owner: Option<(f32, NodeId)> = None;
        for sc in &self.scenario_scopes {
            if sc.scope_node == node.id || sc.active_scenario_id.is_none() {
                continue;
            }
            if let Some(sec) = self.get_node(sc.scope_node) {
                let b = sec.bounds;
                if c.x >= b.x - 2.0 && c.x <= b.x + b.width + 2.0 && c.y >= b.y - 2.0 && c.y <= b.y + b.height + 2.0 {
                    let area = (b.width * b.height).max(0.0);
                    if best_owner.is_none_or(|(ba, _)| area < ba) {
                        best_owner = Some((area, sc.scope_node));
                    }
                }
            }
        }
        if let Some((_, owner_sec)) = best_owner {
            let mut snap = Self::snapshot_node(&node);
            snap.visible = false;
            if let Some(scope) = self.scenario_scope_mut(owner_sec) {
                scope.base_nodes.entry(node.id).or_insert(snap);
            }
        } else if self.scenario_scopes.iter().any(|s| s.active_scenario_id.is_some()) {
            self.scenario_created_nodes.insert(node.id);
        }
        if let Some(&idx) = self.node_index.get(&node.id) {
            if let Some(existing) = self.nodes.get_mut(idx) {
                if existing.id == node.id {
                    *existing = node;
                    return;
                }
            }
        }
        if let Some((idx, existing)) = self
            .nodes
            .iter_mut()
            .enumerate()
            .find(|(_, n)| n.id == node.id)
        {
            *existing = node;
            self.node_index.insert(existing.id, idx);
        } else {
            let idx = self.nodes.len();
            self.node_index.insert(node.id, idx);
            self.nodes.push(node);
        }
    }

    pub fn remove_node(&mut self, id: NodeId) -> Option<Node> {
        let idx = self
            .node_index
            .remove(&id)
            .filter(|&i| self.nodes.get(i).is_some_and(|n| n.id == id))
            .or_else(|| self.nodes.iter().position(|n| n.id == id))?;
        let removed = self.nodes.remove(idx);
        // Shift cached indices for nodes after `idx`
        for (i, n) in self.nodes.iter().enumerate().skip(idx) {
            self.node_index.insert(n.id, i);
        }
        self.node_rtree.remove(id);
        let removed_edges: Vec<EdgeId> = self
            .edges
            .iter()
            .filter(|e| e.source_node == id || e.target_node == id)
            .map(|e| e.id)
            .collect();
        for eid in removed_edges {
            self.remove_edge(eid);
        }
        Some(removed)
    }

    pub fn move_node_to(&mut self, id: NodeId, new_origin: Point) -> bool {
        let Some(node) = self.get_node_mut(id) else {
            return false;
        };
        if node.locked {
            return false;
        }
        node.bounds.x = new_origin.x;
        node.bounds.y = new_origin.y;
        let bounds = node.bounds;
        self.node_rtree.upsert(id, bounds);
        self.refresh_incident_edge_bounds(id);
        true
    }

    pub fn resize_node(&mut self, id: NodeId, new_bounds: Rect, lock_aspect: bool) -> bool {
        let Some(node) = self.get_node_mut(id) else {
            return false;
        };
        if node.locked {
            return false;
        }
        let mut target = new_bounds;
        target.width = target.width.max(20.0);
        target.height = target.height.max(20.0);
        if lock_aspect && node.bounds.height > 0.0 {
            let aspect = node.bounds.width / node.bounds.height;
            target.height = (target.width / aspect).max(20.0);
        }
        node.bounds = target;
        self.node_rtree.upsert(id, target);
        self.refresh_incident_edge_bounds(id);
        true
    }

    fn attach_edge_adj(&mut self, eid: EdgeId, src: NodeId, dst: NodeId) {
        let s = self.node_edges.entry(src).or_default();
        if !s.contains(&eid) {
            s.push(eid);
        }
        if dst != src {
            let d = self.node_edges.entry(dst).or_default();
            if !d.contains(&eid) {
                d.push(eid);
            }
        }
    }

    fn detach_edge_adj(&mut self, eid: EdgeId, src: NodeId, dst: NodeId) {
        if let Some(list) = self.node_edges.get_mut(&src) {
            list.retain(|&id| id != eid);
            if list.is_empty() {
                self.node_edges.remove(&src);
            }
        }
        if dst != src {
            if let Some(list) = self.node_edges.get_mut(&dst) {
                list.retain(|&id| id != eid);
                if list.is_empty() {
                    self.node_edges.remove(&dst);
                }
            }
        }
    }

    pub fn insert_edge(&mut self, edge: Edge) {
        self.next_id = self.next_id.max(edge.id.saturating_add(1));
        let eid = edge.id;
        let o1 = self.owner_scenario_scope_for_node(edge.source_node);
        let o2 = self.owner_scenario_scope_for_node(edge.target_node);
        let owner_sec = match (o1, o2) {
            (Some(a), Some(b)) if a == b => Some(a),
            (Some(a), Some(b)) => {
                let aa = self.get_node(a).map(|n| n.bounds.width * n.bounds.height).unwrap_or(f32::INFINITY);
                let ab = self.get_node(b).map(|n| n.bounds.width * n.bounds.height).unwrap_or(f32::INFINITY);
                Some(if aa <= ab { a } else { b })
            }
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        if let Some(sec_id) = owner_sec {
            let is_active = self.scenario_scope(sec_id).is_some_and(|s| s.active_scenario_id.is_some());
            if is_active {
                let mut snap = Self::snapshot_edge(&edge);
                snap.visible = false;
                if let Some(scope) = self.scenario_scope_mut(sec_id) {
                    scope.base_edges.entry(eid).or_insert(snap);
                }
            }
        } else if self.scenario_scopes.iter().any(|s| s.active_scenario_id.is_some()) {
            self.scenario_created_edges.insert(eid);
        }
        let new_src = edge.source_node;
        let new_dst = edge.target_node;
        let bounds = self.compute_edge_bounds(&edge);
        self.edge_rtree.upsert(eid, bounds);
        if let Some(&idx) = self.edge_index.get(&eid) {
            if let Some(existing) = self.edges.get_mut(idx) {
                if existing.id == eid {
                    let old_src = existing.source_node;
                    let old_dst = existing.target_node;
                    *existing = edge;
                    if old_src != new_src || old_dst != new_dst {
                        self.detach_edge_adj(eid, old_src, old_dst);
                        self.attach_edge_adj(eid, new_src, new_dst);
                    }
                    return;
                }
            }
        }
        if let Some((idx, existing)) = self
            .edges
            .iter_mut()
            .enumerate()
            .find(|(_, e)| e.id == eid)
        {
            let old_src = existing.source_node;
            let old_dst = existing.target_node;
            *existing = edge;
            self.edge_index.insert(eid, idx);
            if old_src != new_src || old_dst != new_dst {
                self.detach_edge_adj(eid, old_src, old_dst);
                self.attach_edge_adj(eid, new_src, new_dst);
            }
        } else {
            let idx = self.edges.len();
            self.edge_index.insert(eid, idx);
            self.edges.push(edge);
            self.attach_edge_adj(eid, new_src, new_dst);
        }
    }

    pub fn remove_edge(&mut self, id: EdgeId) -> Option<Edge> {
        let idx = self
            .edge_index
            .remove(&id)
            .filter(|&i| self.edges.get(i).is_some_and(|e| e.id == id))
            .or_else(|| self.edges.iter().position(|e| e.id == id))?;
        let removed = self.edges.remove(idx);
        self.detach_edge_adj(removed.id, removed.source_node, removed.target_node);
        for (i, e) in self.edges.iter().enumerate().skip(idx) {
            self.edge_index.insert(e.id, i);
        }
        self.edge_rtree.remove(id);
        Some(removed)
    }

    pub fn rebuild_spatial_index(&mut self) {
        self.node_edges.clear();
        for e in &self.edges {
            let s = self.node_edges.entry(e.source_node).or_default();
            if !s.contains(&e.id) {
                s.push(e.id);
            }
            if e.target_node != e.source_node {
                let d = self.node_edges.entry(e.target_node).or_default();
                if !d.contains(&e.id) {
                    d.push(e.id);
                }
            }
        }
        let node_entries: Vec<SpatialEntry<NodeId>> = self
            .nodes
            .iter()
            .map(|n| SpatialEntry {
                id: n.id,
                bounds: n.bounds,
            })
            .collect();
        self.node_rtree.bulk_load(node_entries);

        let edge_entries: Vec<SpatialEntry<EdgeId>> = self
            .edges
            .iter()
            .map(|e| SpatialEntry {
                id: e.id,
                bounds: self.compute_edge_bounds(e),
            })
            .collect();
        self.edge_rtree.bulk_load(edge_entries);
    }

    fn adaptive_side_between(from_bounds: &Rect, to_bounds: &Rect) -> PortSide {
        let c1 = from_bounds.center();
        let c2 = to_bounds.center();
        let dx = c2.x - c1.x;
        let dy = c2.y - c1.y;
        // Aspect-normalized direction so wide boxes naturally use Top/Bottom for targets
        // above/below them and tall boxes use Left/Right for targets beside them.
        let half_w = (from_bounds.width * 0.5).max(16.0);
        let half_h = (from_bounds.height * 0.5).max(16.0);
        let nx = dx.abs() / half_w;
        let ny = dy.abs() / half_h;
        if nx >= ny {
            if dx >= 0.0 { PortSide::Right } else { PortSide::Left }
        } else if dy >= 0.0 {
            PortSide::Bottom
        } else {
            PortSide::Top
        }
    }

    fn resolve_edge_sides_basic(&self, edge: &Edge) -> Option<(PortSide, PortSide)> {
        let src_node = self.get_node(edge.source_node)?;
        let dst_node = self.get_node(edge.target_node)?;
        let is_self_loop = edge.source_node == edge.target_node;
        let src_side = if let Some(anchor) = edge.source_anchor {
            anchor.side
        } else if let Some(pid) = edge.source_port {
            src_node.port_side(pid).unwrap_or(PortSide::Right)
        } else if is_self_loop {
            PortSide::Right
        } else {
            Self::adaptive_side_between(&src_node.bounds, &dst_node.bounds)
        };
        let dst_side = if let Some(anchor) = edge.target_anchor {
            anchor.side
        } else if let Some(pid) = edge.target_port {
            dst_node.port_side(pid).unwrap_or(PortSide::Left)
        } else if is_self_loop {
            match src_side {
                PortSide::Right => PortSide::Top,
                PortSide::Top => PortSide::Left,
                PortSide::Left => PortSide::Bottom,
                PortSide::Bottom => PortSide::Right,
            }
        } else {
            Self::adaptive_side_between(&dst_node.bounds, &src_node.bounds)
        };
        Some((src_side, dst_side))
    }

    /// Distribute multiple Adaptive Auto edges that share `(node_id, side)` cleanly along the border
    /// sorted by the opposite node's perpendicular coordinate so edges never stack or cross.
    /// Explicitly pinned ports or manual perimeter anchors are never moved.
    fn distributed_side_offset(
        &self,
        edge_id: EdgeId,
        node_id: NodeId,
        side: PortSide,
    ) -> Option<f32> {
        let is_adaptive_auto = |pid: Option<PortId>, anchor: Option<EdgeAnchor>| -> bool {
            pid.is_none() && anchor.is_none()
        };
        let attached = self.node_edges.get(&node_id)?;
        if attached.len() <= 1 {
            return None;
        }
        let node = self.get_node(node_id)?;
        let mut siblings: Vec<(f32, EdgeId)> = Vec::with_capacity(attached.len());
        for &eid in attached {
            let Some(e) = self.get_edge(eid) else {
                continue;
            };
            if e.source_node == e.target_node {
                continue;
            }
            let Some((es, ed)) = self.resolve_edge_sides_basic(e) else {
                continue;
            };
            if e.source_node == node_id
                && es == side
                && is_adaptive_auto(e.source_port, e.source_anchor)
            {
                let other_c = self
                    .get_node(e.target_node)
                    .map(|n| n.bounds.center())
                    .unwrap_or_else(|| node.bounds.center());
                let key = match side {
                    PortSide::Left | PortSide::Right => other_c.y,
                    PortSide::Top | PortSide::Bottom => other_c.x,
                };
                siblings.push((key, e.id));
            } else if e.target_node == node_id
                && ed == side
                && is_adaptive_auto(e.target_port, e.target_anchor)
            {
                let other_c = self
                    .get_node(e.source_node)
                    .map(|n| n.bounds.center())
                    .unwrap_or_else(|| node.bounds.center());
                let key = match side {
                    PortSide::Left | PortSide::Right => other_c.y,
                    PortSide::Top | PortSide::Bottom => other_c.x,
                };
                siblings.push((key, e.id));
            }
        }
        if siblings.len() <= 1 {
            return None;
        }
        siblings.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let idx = siblings.iter().position(|(_, id)| *id == edge_id)?;
        let count = siblings.len();
        let spread = ((count - 1) as f32 * 0.16).min(0.64);
        let start = 0.5 - spread * 0.5;
        let t = start + (idx as f32 / (count - 1) as f32) * spread;
        Some(t.clamp(0.14, 0.86))
    }

    pub fn edge_endpoints(&self, edge: &Edge) -> Option<(Point, Point, PortSide, PortSide)> {
        let src_node = self.get_node(edge.source_node)?;
        let dst_node = self.get_node(edge.target_node)?;
        let is_self_loop = edge.source_node == edge.target_node;

        let (mut src_pt, src_side) = if let Some(anchor) = edge.source_anchor {
            (anchor.world_position(&src_node.bounds), anchor.side)
        } else if let Some(pid) = edge.source_port {
            let pt = src_node
                .port_position(pid)
                .unwrap_or_else(|| src_node.bounds.center());
            let side = src_node.port_side(pid).unwrap_or(PortSide::Right);
            (pt, side)
        } else if is_self_loop {
            let c1 = src_node.bounds.center();
            (Point::new(src_node.bounds.right(), c1.y), PortSide::Right)
        } else {
            let side = Self::adaptive_side_between(&src_node.bounds, &dst_node.bounds);
            let pt = EdgeAnchor { side, offset: 0.5 }.world_position(&src_node.bounds);
            (pt, side)
        };

        let (mut dst_pt, dst_side) = if let Some(anchor) = edge.target_anchor {
            (anchor.world_position(&dst_node.bounds), anchor.side)
        } else if let Some(pid) = edge.target_port {
            let pt = dst_node
                .port_position(pid)
                .unwrap_or_else(|| dst_node.bounds.center());
            let side = dst_node.port_side(pid).unwrap_or(PortSide::Left);
            (pt, side)
        } else if is_self_loop {
            let c1 = src_node.bounds.center();
            match src_side {
                PortSide::Right => (Point::new(c1.x, src_node.bounds.y), PortSide::Top),
                PortSide::Top => (Point::new(src_node.bounds.x, c1.y), PortSide::Left),
                PortSide::Left => (Point::new(c1.x, src_node.bounds.bottom()), PortSide::Bottom),
                PortSide::Bottom => (Point::new(src_node.bounds.right(), c1.y), PortSide::Right),
            }
        } else {
            let side = Self::adaptive_side_between(&dst_node.bounds, &src_node.bounds);
            let pt = EdgeAnchor { side, offset: 0.5 }.world_position(&dst_node.bounds);
            (pt, side)
        };

        // Smart port alignment & multi-edge fan-out:
        // 1. If multiple auto/center edges share the same side of a node, spread them evenly
        //    sorted by the opposite node's coordinate so arrows never stack on a single point.
        // 2. Otherwise, for 1-to-1 opposite center/auto edges with no waypoints, align across
        //    their shared overlapping span so edges between different-sized symbols stay straight.
        if !is_self_loop {
            let is_center_port = |node: &Node, pid: Option<PortId>, anchor: Option<EdgeAnchor>| -> bool {
                if anchor.is_some() {
                    return false;
                }
                match pid {
                    None => true,
                    Some(id) => node
                        .ports
                        .iter()
                        .find(|p| p.id == id)
                        .is_none_or(|p| (p.offset - 0.5).abs() < 0.06),
                }
            };
            let src_can_align = is_center_port(src_node, edge.source_port, edge.source_anchor);
            let dst_can_align = is_center_port(dst_node, edge.target_port, edge.target_anchor);
            let src_is_auto = edge.source_port.is_none() && edge.source_anchor.is_none();
            let dst_is_auto = edge.target_port.is_none() && edge.target_anchor.is_none();

            let src_spread = if src_is_auto {
                self.distributed_side_offset(edge.id, edge.source_node, src_side)
            } else {
                None
            };
            let dst_spread = if dst_is_auto {
                self.distributed_side_offset(edge.id, edge.target_node, dst_side)
            } else {
                None
            };

            if let Some(t) = src_spread {
                src_pt = EdgeAnchor { side: src_side, offset: t }.world_position(&src_node.bounds);
            }
            if let Some(t) = dst_spread {
                dst_pt = EdgeAnchor { side: dst_side, offset: t }.world_position(&dst_node.bounds);
            }

            if edge.waypoints.is_empty()
                && src_can_align
                && dst_can_align
                && src_spread.is_none()
                && dst_spread.is_none()
            {
                let horiz_facing = matches!(
                    (src_side, dst_side),
                    (PortSide::Right, PortSide::Left) | (PortSide::Left, PortSide::Right)
                );
                let vert_facing = matches!(
                    (src_side, dst_side),
                    (PortSide::Bottom, PortSide::Top) | (PortSide::Top, PortSide::Bottom)
                );

                if horiz_facing {
                    let pad_s = (src_node.bounds.height * 0.14).clamp(4.0, 16.0);
                    let pad_d = (dst_node.bounds.height * 0.14).clamp(4.0, 16.0);
                    let ov_min = (src_node.bounds.y + pad_s).max(dst_node.bounds.y + pad_d);
                    let ov_max = (src_node.bounds.bottom() - pad_s).min(dst_node.bounds.bottom() - pad_d);
                    if ov_min <= ov_max {
                        let smaller_cy = if src_node.bounds.height <= dst_node.bounds.height {
                            src_node.bounds.center().y
                        } else {
                            dst_node.bounds.center().y
                        };
                        let aligned_y = smaller_cy.clamp(ov_min, ov_max);
                        src_pt.y = aligned_y;
                        dst_pt.y = aligned_y;
                    }
                } else if vert_facing {
                    let pad_s = (src_node.bounds.width * 0.14).clamp(4.0, 16.0);
                    let pad_d = (dst_node.bounds.width * 0.14).clamp(4.0, 16.0);
                    let ov_min = (src_node.bounds.x + pad_s).max(dst_node.bounds.x + pad_d);
                    let ov_max = (src_node.bounds.right() - pad_s).min(dst_node.bounds.right() - pad_d);
                    if ov_min <= ov_max {
                        let smaller_cx = if src_node.bounds.width <= dst_node.bounds.width {
                            src_node.bounds.center().x
                        } else {
                            dst_node.bounds.center().x
                        };
                        let aligned_x = smaller_cx.clamp(ov_min, ov_max);
                        src_pt.x = aligned_x;
                        dst_pt.x = aligned_x;
                    }
                }
            }
        }

        Some((src_pt, dst_pt, src_side, dst_side))
    }

    fn compute_edge_bounds(&self, edge: &Edge) -> Rect {
        let Some((p0, p1, _, _)) = self.edge_endpoints(edge) else {
            return Rect::new(0.0, 0.0, 1.0, 1.0);
        };
        let mut rect = Rect::new(
            p0.x.min(p1.x),
            p0.y.min(p1.y),
            (p0.x - p1.x).abs(),
            (p0.y - p1.y).abs(),
        );
        for wp in &edge.waypoints {
            let wp_rect = Rect::new(wp.x, wp.y, 0.0, 0.0);
            rect = rect.union(&wp_rect);
        }
        let pad = if edge.source_node == edge.target_node {
            72.0
        } else {
            24.0
        };
        rect.expand(pad)
    }

    fn refresh_incident_edge_bounds(&mut self, node_id: NodeId) {
        let updates: Vec<(EdgeId, Rect)> = self
            .edges
            .iter()
            .filter(|e| e.source_node == node_id || e.target_node == node_id)
            .map(|e| (e.id, self.compute_edge_bounds(e)))
            .collect();
        for (eid, bounds) in updates {
            self.edge_rtree.upsert(eid, bounds);
        }
    }

    pub fn query_visible_nodes(&self, frustum: &Rect) -> Vec<&Node> {
        let ids = self.node_rtree.query_rect(frustum);
        let mut visible: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.visible && ids.contains(&n.id))
            .collect();
        visible.sort_by_key(|n| (n.z_index, n.id));
        visible
    }

    pub fn query_visible_edges(&self, frustum: &Rect) -> Vec<&Edge> {
        let ids = self.edge_rtree.query_rect(frustum);
        let mut visible: Vec<&Edge> = self.edges.iter().filter(|e| ids.contains(&e.id)).collect();
        visible.sort_by_key(|e| (e.z_index, e.id));
        visible
    }

    pub fn hit_test_node(&self, world_pt: Point) -> Option<NodeId> {
        let candidates = self.node_rtree.query_point(world_pt);
        self.nodes
            .iter()
            .filter(|n| n.visible && candidates.contains(&n.id) && n.bounds.contains_point(world_pt))
            .max_by_key(|n| {
                let tier: u8 = if n.is_section
                    || matches!(n.shape, ShapeKind::Section | ShapeKind::IsoPlatform)
                {
                    0
                } else {
                    1
                };
                (tier, n.z_index, n.id)
            })
            .map(|n| n.id)
    }

    /// Clears dangling, self-referential, and cyclic `parent_id` links in `O(N)` time
    /// using iterative 3-color cycle detection (no call-stack recursion).
    pub fn sanitize_parent_links(&mut self) {
        let n = self.nodes.len();
        if n == 0 {
            return;
        }
        let id_to_idx: HashMap<NodeId, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| (node.id, idx))
            .collect();

        // First clear dangling and self-referential parent links.
        for node in &mut self.nodes {
            if let Some(pid) = node.parent_id {
                if pid == node.id || !id_to_idx.contains_key(&pid) {
                    node.parent_id = None;
                }
            }
        }

        // Iterative 3-color cycle detection: 0 = unvisited, 1 = visiting, 2 = done.
        let mut state = vec![0u8; n];
        let mut path: Vec<usize> = Vec::new();
        for start in 0..n {
            if state[start] != 0 {
                continue;
            }
            path.clear();
            let mut curr = start;
            loop {
                state[curr] = 1;
                path.push(curr);
                let next_opt = self.nodes[curr]
                    .parent_id
                    .and_then(|pid| id_to_idx.get(&pid).copied());
                match next_opt {
                    None => break,
                    Some(next) => {
                        if state[next] == 1 {
                            // Cycle detected: sever back-edge from `curr` to `next`.
                            self.nodes[curr].parent_id = None;
                            break;
                        } else if state[next] == 2 {
                            break;
                        } else {
                            curr = next;
                        }
                    }
                }
            }
            for &idx in &path {
                state[idx] = 2;
            }
        }
    }

    pub fn normalize_layer_order(&mut self) {
        self.sanitize_parent_links();
        let n = self.nodes.len();
        if n == 0 {
            return;
        }

        let mut order: Vec<(i32, NodeId, usize)> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| (node.z_index, node.id, idx))
            .collect();
        order.sort_by_key(|&(z, id, _)| (z, id));

        let mut z_vals = vec![0i32; n];
        for (rank, &(_, _, idx)) in order.iter().enumerate() {
            z_vals[idx] = i32::try_from(rank).unwrap_or(i32::MAX);
        }

        let id_to_idx: HashMap<NodeId, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| (node.id, idx))
            .collect();

        // Iterative memoized parent-before-child propagation in O(N) time.
        let mut resolved = vec![false; n];
        let mut chain: Vec<usize> = Vec::new();
        for start in 0..n {
            if resolved[start] {
                continue;
            }
            chain.clear();
            let mut curr = start;
            while !resolved[curr] {
                chain.push(curr);
                match self.nodes[curr]
                    .parent_id
                    .and_then(|pid| id_to_idx.get(&pid).copied())
                {
                    Some(parent_idx) => curr = parent_idx,
                    None => break,
                }
            }
            for &idx in chain.iter().rev() {
                if let Some(parent_idx) = self.nodes[idx]
                    .parent_id
                    .and_then(|pid| id_to_idx.get(&pid).copied())
                {
                    let min_child_z = z_vals[parent_idx].saturating_add(1);
                    if z_vals[idx] < min_child_z {
                        z_vals[idx] = min_child_z;
                    }
                }
                resolved[idx] = true;
            }
        }

        for (idx, node) in self.nodes.iter_mut().enumerate() {
            node.z_index = z_vals[idx];
        }
    }

    pub fn hierarchical_layers_for_panel(&self) -> Vec<LayerRow> {
        let mut children_map: HashMap<Option<NodeId>, Vec<&Node>> = HashMap::new();
        let existing: HashSet<NodeId> = self.nodes.iter().map(|n| n.id).collect();
        for node in &self.nodes {
            let parent = node
                .parent_id
                .filter(|&pid| pid != node.id && existing.contains(&pid));
            children_map.entry(parent).or_default().push(node);
        }
        for list in children_map.values_mut() {
            list.sort_by(|a, b| b.z_index.cmp(&a.z_index).then_with(|| b.id.cmp(&a.id)));
        }
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut visited = HashSet::with_capacity(self.nodes.len());
        let mut stack: Vec<(NodeId, usize)> = Vec::new();

        if let Some(roots) = children_map.get(&None) {
            for node in roots.iter().rev() {
                stack.push((node.id, 0));
            }
        }

        while let Some((node_id, depth)) = stack.pop() {
            if visited.insert(node_id) {
                out.push(LayerRow { node_id, depth });
                if let Some(children) = children_map.get(&Some(node_id)) {
                    for child in children.iter().rev() {
                        if !visited.contains(&child.id) {
                            stack.push((child.id, depth + 1));
                        }
                    }
                }
            }
        }

        // Fallback: append any unvisited nodes (e.g. from pure parent cycles) at depth 0.
        if visited.len() < self.nodes.len() {
            let mut unvisited: Vec<&Node> = self
                .nodes
                .iter()
                .filter(|n| !visited.contains(&n.id))
                .collect();
            unvisited.sort_by(|a, b| b.z_index.cmp(&a.z_index).then_with(|| b.id.cmp(&a.id)));
            for node in unvisited {
                if visited.insert(node.id) {
                    out.push(LayerRow {
                        node_id: node.id,
                        depth: 0,
                    });
                }
            }
        }
        out
    }

    pub fn bring_to_front(&mut self, ids: &[NodeId]) {
        let max_z = self.nodes.iter().map(|n| n.z_index).max().unwrap_or(0);
        let set: HashSet<NodeId> = ids.iter().copied().collect();
        let mut next = max_z.saturating_add(1);
        for node in &mut self.nodes {
            if set.contains(&node.id) {
                node.z_index = next;
                next = next.saturating_add(1);
            }
        }
        self.normalize_layer_order();
    }

    pub fn send_to_back(&mut self, ids: &[NodeId]) {
        let min_z = self.nodes.iter().map(|n| n.z_index).min().unwrap_or(0);
        let set: HashSet<NodeId> = ids.iter().copied().collect();
        let count = i32::try_from(ids.len()).unwrap_or(i32::MAX);
        let mut next = min_z.saturating_sub(count).saturating_sub(1);
        for node in &mut self.nodes {
            if set.contains(&node.id) {
                node.z_index = next;
                next = next.saturating_add(1);
            }
        }
        self.normalize_layer_order();
    }

    pub fn bring_forward(&mut self, ids: &[NodeId]) {
        let set: HashSet<NodeId> = ids.iter().copied().collect();
        for node in &mut self.nodes {
            if set.contains(&node.id) {
                node.z_index = node.z_index.saturating_add(2);
            }
        }
        self.normalize_layer_order();
    }

    pub fn send_backward(&mut self, ids: &[NodeId]) {
        let set: HashSet<NodeId> = ids.iter().copied().collect();
        for node in &mut self.nodes {
            if set.contains(&node.id) {
                node.z_index = node.z_index.saturating_sub(2);
            }
        }
        self.normalize_layer_order();
    }

    pub fn descendant_ids(&self, root: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        let mut seen = HashSet::new();
        seen.insert(root);
        while let Some(curr) = stack.pop() {
            for node in &self.nodes {
                if node.parent_id == Some(curr) && seen.insert(node.id) {
                    out.push(node.id);
                    stack.push(node.id);
                }
            }
        }
        out
    }

    pub fn move_node_with_descendants(&mut self, id: NodeId, dx: f32, dy: f32) {
        if self.get_node(id).is_some_and(|n| n.locked) {
            return;
        }
        let mut targets = vec![id];
        targets.extend(self.descendant_ids(id));
        for tid in targets {
            if let Some(n) = self.get_node(tid) {
                if !n.locked {
                    let pt = Point::new(n.bounds.x + dx, n.bounds.y + dy);
                    self.move_node_to(tid, pt);
                }
            }
        }
    }

    pub fn group_into_section(&mut self, ids: &[NodeId], title: impl Into<String>) -> Option<NodeId> {
        let mut union_rect: Option<Rect> = None;
        for &id in ids {
            if let Some(n) = self.get_node(id) {
                union_rect = Some(match union_rect {
                    Some(acc) => acc.union(&n.bounds),
                    None => n.bounds,
                });
            }
        }
        let bounds = union_rect?.expand(28.0);
        let section_bounds = Rect::new(bounds.x, bounds.y - 22.0, bounds.width, bounds.height + 22.0);
        let sid = self.allocate_id();
        let mut section = Node::new_shape(sid, title, section_bounds, ShapeKind::Section);
        section.z_index = self
            .nodes
            .iter()
            .map(|n| n.z_index)
            .min()
            .unwrap_or(0)
            .saturating_sub(1);
        self.insert_node(section);
        let id_set: HashSet<NodeId> = ids.iter().copied().collect();
        for node in &mut self.nodes {
            if id_set.contains(&node.id) && node.id != sid {
                node.parent_id = Some(sid);
            }
        }
        self.normalize_layer_order();
        Some(sid)
    }

    pub fn fit_section_to_children(&mut self, section_id: NodeId) -> bool {
        let mut union_rect: Option<Rect> = None;
        for n in &self.nodes {
            if n.parent_id == Some(section_id) {
                union_rect = Some(match union_rect {
                    Some(acc) => acc.union(&n.bounds),
                    None => n.bounds,
                });
            }
        }
        let Some(bounds) = union_rect else {
            return false;
        };
        let padded = Rect::new(
            bounds.x - 24.0,
            bounds.y - 44.0,
            bounds.width + 48.0,
            bounds.height + 68.0,
        );
        self.resize_node(section_id, padded, false)
    }

    pub fn detach_from_parent(&mut self, ids: &[NodeId]) {
        let set: HashSet<NodeId> = ids.iter().copied().collect();
        for node in &mut self.nodes {
            if set.contains(&node.id) {
                node.parent_id = None;
            }
        }
        self.normalize_layer_order();
    }

    pub fn auto_attach_to_section(&mut self, node_id: NodeId) {
        let Some(node) = self.get_node(node_id) else {
            return;
        };
        if node.is_section {
            return;
        }
        let center = node.bounds.center();
        let found = self
            .nodes
            .iter()
            .filter(|s| s.is_section && s.id != node_id && s.visible && s.bounds.contains_point(center))
            .max_by_key(|s| (s.z_index, s.id))
            .map(|s| s.id);
        if let Some(n) = self.get_node_mut(node_id) {
            n.parent_id = found;
        }
        self.normalize_layer_order();
    }

    /// Magnetic port snapping: find nearest port within `snap_radius` world units.
    pub fn find_nearest_port(
        &self,
        world_pt: Point,
        snap_radius: f32,
        exclude_node: Option<NodeId>,
    ) -> Option<(NodeId, PortId, Point)> {
        let search_box = Rect::new(
            world_pt.x - snap_radius,
            world_pt.y - snap_radius,
            snap_radius * 2.0,
            snap_radius * 2.0,
        );
        let candidate_ids = self.node_rtree.query_rect(&search_box);
        let mut best: Option<(f32, NodeId, PortId, Point)> = None;
        for node in self.nodes.iter().filter(|n| candidate_ids.contains(&n.id)) {
            if Some(node.id) == exclude_node {
                continue;
            }
            for port in &node.ports {
                let pos = port.world_position(&node.bounds);
                let dist = pos.distance_to(world_pt);
                if dist <= snap_radius && best.is_none_or(|(best_d, ..)| dist < best_d) {
                    best = Some((dist, node.id, port.id, pos));
                }
            }
        }
        best.map(|(_, nid, pid, pt)| (nid, pid, pt))
    }

    /// Resolve a drag-from-port drop point, supporting both inter-node connections and self-loops.
    pub fn resolve_connection_target_from_port(
        &self,
        drop_world_pt: Point,
        snap_radius: f32,
        src_node: NodeId,
        src_port: PortId,
    ) -> Option<(NodeId, Option<PortId>, Point)> {
        let search_box = Rect::new(
            drop_world_pt.x - snap_radius,
            drop_world_pt.y - snap_radius,
            snap_radius * 2.0,
            snap_radius * 2.0,
        );
        let candidate_ids = self.node_rtree.query_rect(&search_box);
        let mut best_port: Option<(u8, f32, NodeId, PortId, Point)> = None;
        for node in self.nodes.iter().filter(|n| n.visible && candidate_ids.contains(&n.id)) {
            let tier: u8 = if node.is_section
                || matches!(node.shape, ShapeKind::Section | ShapeKind::IsoPlatform)
            {
                1
            } else {
                0
            };
            for port in &node.ports {
                if node.id == src_node && port.id == src_port {
                    continue;
                }
                let pos = port.world_position(&node.bounds);
                let dist = pos.distance_to(drop_world_pt);
                if dist <= snap_radius
                    && best_port.is_none_or(|(bt, bd, ..)| tier < bt || (tier == bt && dist < bd))
                {
                    best_port = Some((tier, dist, node.id, port.id, pos));
                }
            }
        }
        if let Some((_, _, nid, pid, pt)) = best_port {
            return Some((nid, Some(pid), pt));
        }

        if let Some(target_node) = self
            .nodes
            .iter()
            .filter(|n| {
                n.visible
                    && !n.is_section
                    && candidate_ids.contains(&n.id)
                    && n.bounds.expand(12.0).contains_point(drop_world_pt)
            })
            .max_by_key(|n| (n.z_index, n.id))
        {
            if let Some((pid, pt)) = target_node
                .ports
                .iter()
                .filter(|p| !(target_node.id == src_node && p.id == src_port))
                .map(|p| (p.id, p.world_position(&target_node.bounds)))
                .min_by(|a, b| {
                    a.1.distance_to(drop_world_pt)
                        .partial_cmp(&b.1.distance_to(drop_world_pt))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            {
                return Some((target_node.id, Some(pid), pt));
            }
            if target_node.id == src_node {
                if let Some(pt) = target_node.port_position(src_port) {
                    return Some((src_node, Some(src_port), pt));
                }
            }
            return Some((target_node.id, None, target_node.bounds.center()));
        }
        None
    }

    /// Resolve a drag-from-port drop point: snaps to any port within `snap_radius`, or if dropped
    /// anywhere on a target node's body, snaps to the closest port on that node.
    pub fn resolve_connection_target(
        &self,
        drop_world_pt: Point,
        snap_radius: f32,
        exclude_node: NodeId,
    ) -> Option<(NodeId, Option<PortId>, Point)> {
        if let Some((nid, pid, pt)) =
            self.find_nearest_port(drop_world_pt, snap_radius, Some(exclude_node))
        {
            return Some((nid, Some(pid), pt));
        }
        // Fallback: if dropped anywhere inside or within margin of a node body, pick its nearest port
        let expanded = Rect::new(
            drop_world_pt.x - snap_radius,
            drop_world_pt.y - snap_radius,
            snap_radius * 2.0,
            snap_radius * 2.0,
        );
        let candidates = self.node_rtree.query_rect(&expanded);
        let target_node = self
            .nodes
            .iter()
            .filter(|n| {
                n.id != exclude_node
                    && candidates.contains(&n.id)
                    && n.bounds.expand(12.0).contains_point(drop_world_pt)
            })
            .max_by_key(|n| (n.z_index, n.id))?;

        if let Some((pid, pt)) = target_node
            .ports
            .iter()
            .map(|p| (p.id, p.world_position(&target_node.bounds)))
            .min_by(|a, b| {
                a.1.distance_to(drop_world_pt)
                    .partial_cmp(&b.1.distance_to(drop_world_pt))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            Some((target_node.id, Some(pid), pt))
        } else {
            Some((target_node.id, None, target_node.bounds.center()))
        }
    }

    /// Replace an edge's custom routing waypoints and update its spatial index envelope.
    pub fn set_edge_waypoints(&mut self, edge_id: EdgeId, waypoints: Vec<Point>) -> bool {
        let Some(edge) = self.get_edge_mut(edge_id) else {
            return false;
        };
        edge.waypoints = waypoints;
        let updated = edge.clone();
        let bounds = self.compute_edge_bounds(&updated);
        self.edge_rtree.upsert(edge_id, bounds);
        true
    }

    /// Move a single waypoint `index` on `edge_id` to `new_pos` (or insert if empty).
    pub fn move_edge_waypoint(&mut self, edge_id: EdgeId, index: usize, new_pos: Point) -> bool {
        let Some(edge) = self.get_edge_mut(edge_id) else {
            return false;
        };
        if index < edge.waypoints.len() {
            edge.waypoints[index] = new_pos;
        } else {
            edge.waypoints.push(new_pos);
        }
        let updated = edge.clone();
        let bounds = self.compute_edge_bounds(&updated);
        self.edge_rtree.upsert(edge_id, bounds);
        true
    }

    /// Reconnect an edge's source and/or target node & port handles.
    pub fn reconnect_edge(
        &mut self,
        edge_id: EdgeId,
        new_source: (NodeId, Option<PortId>),
        new_target: (NodeId, Option<PortId>),
    ) -> bool {
        let Some(edge) = self.get_edge_mut(edge_id) else {
            return false;
        };
        edge.source_node = new_source.0;
        edge.source_port = new_source.1;
        edge.target_node = new_target.0;
        edge.target_port = new_target.1;
        let updated = edge.clone();
        let bounds = self.compute_edge_bounds(&updated);
        self.edge_rtree.upsert(edge_id, bounds);
        true
    }

    /// Draw.io quick-add directional arrow action: clones `source_id` in `dir` and connects with an edge.
    pub fn quick_clone_and_connect(
        &mut self,
        source_id: NodeId,
        dir: QuickConnectDirection,
        gap: f32,
    ) -> Option<(NodeId, EdgeId)> {
        let src = self.get_node(source_id)?.clone();
        let new_node_id = self.allocate_id();
        let new_edge_id = self.allocate_id();

        let new_bounds = match dir {
            QuickConnectDirection::Right => Rect::new(
                src.bounds.right() + gap,
                src.bounds.y,
                src.bounds.width,
                src.bounds.height,
            ),
            QuickConnectDirection::Left => Rect::new(
                src.bounds.x - src.bounds.width - gap,
                src.bounds.y,
                src.bounds.width,
                src.bounds.height,
            ),
            QuickConnectDirection::Down => Rect::new(
                src.bounds.x,
                src.bounds.bottom() + gap,
                src.bounds.width,
                src.bounds.height,
            ),
            QuickConnectDirection::Up => Rect::new(
                src.bounds.x,
                src.bounds.y - src.bounds.height - gap,
                src.bounds.width,
                src.bounds.height,
            ),
        };

        let mut cloned = Node::new_react_flow_card(new_node_id, src.title.clone(), new_bounds);
        cloned.shape = src.shape.clone();
        cloned.style = src.style.clone();
        cloned.text_style = src.text_style.clone();

        self.insert_node(cloned);
        let edge = Edge::new_bezier(new_edge_id, source_id, new_node_id);
        self.insert_edge(edge);
        Some((new_node_id, new_edge_id))
    }

    pub fn world_bounds(&self) -> Option<Rect> {
        self.node_rtree.total_bounds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_graph_node_cards_ports_and_quick_connect() {
        let mut graph = SceneGraph::new();
        let n1 = Node::new_react_flow_card(1, "API Gateway", Rect::new(100.0, 100.0, 180.0, 80.0));
        graph.insert_node(n1);

        let (n2_id, e1_id) = graph
            .quick_clone_and_connect(1, QuickConnectDirection::Right, 80.0)
            .expect("should clone and connect");
        assert_eq!(graph.nodes().len(), 2);
        assert_eq!(graph.edges().len(), 1);
        assert_eq!(graph.get_edge(e1_id).unwrap().target_node, n2_id);

        // Magnetic port snapping near right handle of node 1 (280, 140)
        let snap = graph
            .find_nearest_port(Point::new(284.0, 138.0), 12.0, None)
            .expect("should snap to port");
        assert_eq!(snap.0, 1);
        assert!((snap.2.x - 280.0).abs() < 1e-3);
        assert!((snap.2.y - 140.0).abs() < 1e-3);

        // Dropping inside node 2 body snaps to its nearest port
        let target_hit = graph
            .resolve_connection_target(Point::new(370.0, 140.0), 16.0, 1)
            .expect("should resolve target node and port");
        assert_eq!(target_hit.0, n2_id);
        assert!(target_hit.1.is_some());

        // Adjusting edge waypoints
        assert!(graph.move_edge_waypoint(e1_id, 0, Point::new(320.0, 60.0)));
        assert_eq!(
            graph.get_edge(e1_id).unwrap().waypoints,
            vec![Point::new(320.0, 60.0)]
        );
    }

    #[test]
    fn cyclic_and_deep_parent_chains_do_not_overflow_or_drop_nodes() {
        // 1. Pure cycle + dangling + self-referential links
        let mut graph = SceneGraph::new();
        let mut a = Node::new_react_flow_card(1, "A", Rect::new(0.0, 0.0, 80.0, 40.0));
        let mut b = Node::new_react_flow_card(2, "B", Rect::new(0.0, 0.0, 80.0, 40.0));
        let mut c = Node::new_react_flow_card(3, "C", Rect::new(0.0, 0.0, 80.0, 40.0));
        let mut d = Node::new_react_flow_card(4, "D", Rect::new(0.0, 0.0, 80.0, 40.0));
        a.parent_id = Some(2);
        b.parent_id = Some(1);
        c.parent_id = Some(3); // self-ref
        d.parent_id = Some(999); // dangling
        graph.insert_node(a);
        graph.insert_node(b);
        graph.insert_node(c);
        graph.insert_node(d);

        // Even before sanitize, hierarchical_layers_for_panel must return all 4 nodes
        let rows_before = graph.hierarchical_layers_for_panel();
        assert_eq!(rows_before.len(), 4);

        graph.normalize_layer_order();
        assert_eq!(graph.get_node(3).unwrap().parent_id, None);
        assert_eq!(graph.get_node(4).unwrap().parent_id, None);
        // At least one edge of the 1<->2 cycle must be broken
        assert!(
            graph.get_node(1).unwrap().parent_id.is_none()
                || graph.get_node(2).unwrap().parent_id.is_none()
        );
        let rows_after = graph.hierarchical_layers_for_panel();
        assert_eq!(rows_after.len(), 4);

        // 2. 10,000-deep parent chain must not stack-overflow
        let mut deep = SceneGraph::new();
        let depth = 10_000u64;
        for id in 1..=depth {
            let mut n = Node::new_react_flow_card(id, "N", Rect::new(0.0, 0.0, 40.0, 40.0));
            if id > 1 {
                n.parent_id = Some(id - 1);
            }
            deep.insert_node(n);
        }
        deep.normalize_layer_order();
        let deep_rows = deep.hierarchical_layers_for_panel();
        assert_eq!(deep_rows.len(), depth as usize);
        assert_eq!(deep_rows.first().unwrap().depth, 0);
        assert_eq!(deep_rows.last().unwrap().depth, (depth - 1) as usize);
    }

    #[test]
    fn u64_max_node_id_and_z_index_saturation_do_not_panic() {
        let mut graph = SceneGraph::new();
        let mut max_node =
            Node::new_react_flow_card(u64::MAX, "Max", Rect::new(0.0, 0.0, 120.0, 60.0));
        max_node.z_index = i32::MAX;
        graph.insert_node(max_node);
        let _ = graph.allocate_id();
        graph.bring_to_front(&[u64::MAX]);
        graph.bring_forward(&[u64::MAX]);
        if let Some(n) = graph.get_node_mut(u64::MAX) {
            n.z_index = i32::MIN;
        }
        graph.send_to_back(&[u64::MAX]);
        graph.send_backward(&[u64::MAX]);
        assert!(graph.get_node(u64::MAX).is_some());
    }

    #[test]
    fn different_sized_nodes_align_opposite_edge_endpoints() {
        let mut graph = SceneGraph::new();
        // Tall node on the left (y = 100..340, center_y = 220)
        let tall = Node::new_react_flow_card(1, "Tall", Rect::new(0.0, 100.0, 120.0, 240.0));
        // Short node on the right (y = 120..190, center_y = 155)
        let short = Node::new_react_flow_card(2, "Short", Rect::new(260.0, 120.0, 100.0, 70.0));
        graph.insert_node(tall);
        graph.insert_node(short);

        let edge = Edge::new_bezier(10, 1, 2);
        let (p0, p1, s0, s1) = graph.edge_endpoints(&edge).unwrap();
        assert_eq!(s0, PortSide::Right);
        assert_eq!(s1, PortSide::Left);
        // Both endpoints must share the exact aligned Y (155.0 = short node center) for a straight horizontal edge!
        assert!((p0.y - p1.y).abs() < 0.01, "expected aligned horizontal edge: p0={p0:?}, p1={p1:?}");
        assert!((p0.y - 155.0).abs() < 0.01, "expected y=155.0, got {}", p0.y);
    }

    #[test]
    fn dynamic_edge_anchor_attaches_along_perimeter() {
        let mut graph = SceneGraph::new();
        graph.insert_node(Node::new_react_flow_card(1, "A", Rect::new(0.0, 0.0, 120.0, 100.0)));
        graph.insert_node(Node::new_react_flow_card(2, "B", Rect::new(260.0, 0.0, 120.0, 100.0)));
        let mut edge = Edge::new_bezier(10, 1, 2);
        edge.source_anchor = Some(EdgeAnchor { side: PortSide::Right, offset: 0.25 });
        edge.target_anchor = Some(EdgeAnchor { side: PortSide::Top, offset: 0.75 });
        graph.insert_edge(edge.clone());

        let (p0, p1, s0, s1) = graph.edge_endpoints(&edge).unwrap();
        assert_eq!(s0, PortSide::Right);
        assert_eq!(s1, PortSide::Top);
        assert!((p0.x - 120.0).abs() < 0.01 && (p0.y - 25.0).abs() < 0.01);
        assert!((p1.x - 350.0).abs() < 0.01 && (p1.y - 0.0).abs() < 0.01);
    }

    #[test]
    fn multiple_edges_on_same_side_auto_distribute_without_stacking() {
        let mut graph = SceneGraph::new();
        graph.insert_node(Node::new_react_flow_card(1, "Hub", Rect::new(0.0, 0.0, 120.0, 200.0)));
        graph.insert_node(Node::new_react_flow_card(2, "TopDst", Rect::new(260.0, 0.0, 100.0, 60.0)));
        graph.insert_node(Node::new_react_flow_card(3, "BotDst", Rect::new(260.0, 140.0, 100.0, 60.0)));
        let e1 = Edge::new_bezier(10, 1, 2);
        let e2 = Edge::new_bezier(11, 1, 3);
        graph.insert_edge(e1.clone());
        graph.insert_edge(e2.clone());

        let (p1_src, _, _, _) = graph.edge_endpoints(&e1).unwrap();
        let (p2_src, _, _, _) = graph.edge_endpoints(&e2).unwrap();
        assert!(p1_src.y < p2_src.y - 10.0, "expected distributed non-crossing ports: p1={p1_src:?}, p2={p2_src:?}");
    }

    #[test]
    fn scenario_timeline_and_text_style_isolation() {
        let mut graph = SceneGraph::new();
        // Outer Scenario Boundary (100) + Nested Inner Scenario Boundary (200)
        let outer = Node::new_shape(100, "Outer Zone", Rect::new(-20.0, -20.0, 700.0, 520.0), ShapeKind::Section);
        graph.insert_node(outer);
        graph.enable_scenario_boundary(100);

        let inner = Node::new_shape(200, "Inner DB Zone", Rect::new(360.0, 20.0, 280.0, 240.0), ShapeKind::Section);
        graph.insert_node(inner);
        graph.enable_scenario_boundary(200);

        let tl1 = Node::new_shape(1, "Outer Roadmap", Rect::new(0.0, 0.0, 300.0, 190.0), ShapeKind::Timeline);
        graph.insert_node(tl1);
        let db = Node::new_shape(4, "Primary DB", Rect::new(400.0, 80.0, 120.0, 80.0), ShapeKind::Cylinder);
        graph.insert_node(db);
        let outside = Node::new_shape(3, "Outside", Rect::new(900.0, 0.0, 120.0, 80.0), ShapeKind::RoundedRect);
        graph.insert_node(outside);

        // Verify nearest-enclosing-boundary ownership
        assert_eq!(graph.owner_scenario_scope_for_node(1), Some(100));
        assert_eq!(graph.owner_scenario_scope_for_node(4), Some(200));
        assert_eq!(graph.owner_scenario_scope_for_node(200), Some(100));
        assert_eq!(graph.owner_scenario_scope_for_node(3), None);

        // Outer Scenario 1 edits outer roadmap to 2026
        let o1 = graph.create_scope_scenario(100, "2026 Plan", false);
        graph.get_node_mut(1).unwrap().timeline_items[0].date = "2026".into();

        // Inner Scenario 1 renames DB to "Failover DB" WITHOUT affecting Outer Scenario 1!
        let i1 = graph.create_scope_scenario(200, "DB Failover", false);
        graph.get_node_mut(4).unwrap().title = "Failover DB".into();

        // Switch Outer back to Base -> Outer roadmap resets to Q1, while Inner DB stays "Failover DB"!
        graph.switch_scope_scenario(100, None);
        assert_eq!(graph.get_node(1).unwrap().timeline_items[0].date, "Q1");
        assert_eq!(graph.get_node(4).unwrap().title, "Failover DB");

        // Switch Inner back to Base -> Inner DB resets to "Primary DB"
        graph.switch_scope_scenario(200, None);
        assert_eq!(graph.get_node(4).unwrap().title, "Primary DB");

        // Re-activate both -> each restores its own independent delta
        graph.switch_scope_scenario(100, Some(&o1));
        graph.switch_scope_scenario(200, Some(&i1));
        assert_eq!(graph.get_node(1).unwrap().timeline_items[0].date, "2026");
        assert_eq!(graph.get_node(4).unwrap().title, "Failover DB");

        // Deleting a node in Outer Scenario 1 only hides it in Outer Scenario 1
        graph.delete_node_respecting_scenario(1);
        assert!(!graph.get_node(1).unwrap().visible);
        graph.switch_scope_scenario(100, None);
        assert!(graph.get_node(1).unwrap().visible);
    }
}
