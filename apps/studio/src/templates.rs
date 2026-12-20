use rustflow_core::{
    BorderStyle, ColorRgba, Edge, EdgeAnimation, EdgeArrowStyle, EdgeKind, Node, NodeHitEffect,
    NodeId, Rect, SceneGraph, ShapeKind, SymbolIcon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateConfig {
    pub primary_instances: u16,
    pub control_instances: u16,
    pub worker_instances: u16,
}

impl Default for TemplateConfig {
    fn default() -> Self {
        Self {
            primary_instances: 3,
            control_instances: 3,
            worker_instances: 2,
        }
    }
}

pub fn template_config_labels(template_id: &str) -> (&'static str, &'static str, &'static str) {
    match template_id {
        "apache-kafka" | "confluent-kafka" | "redhat-amq-streams" | "aws-msk" => {
            ("Brokers", "Controllers / ZK", "Consumers")
        }
        "azure-eventhubs-kafka" => ("Event Hubs", "Partitions", "Consumers"),
        "cloud-microservices" => ("Service Pods", "DB Replicas", "Workers"),
        "ai-rag-pipeline" => ("Orchestrators", "Vector Nodes", "LLM Endpoints"),
        _ => ("CI Runners", "Registry", "K8s Pods"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateCategory {
    All,
    Streaming,
    Cloud,
    AiData,
    DevOps,
}

impl TemplateCategory {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Streaming => "Kafka & Streaming",
            Self::Cloud => "Cloud & Microservices",
            Self::AiData => "AI & Data",
            Self::DevOps => "DevOps & CI/CD",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TemplateVariant {
    pub id: &'static str,
    pub short_label: &'static str,
    pub label: &'static str,
    pub architecture_note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct DiagramTemplate {
    pub id: &'static str,
    pub short_name: &'static str,
    pub name: &'static str,
    pub vendor: &'static str,
    pub category: TemplateCategory,
    pub icon: SymbolIcon,
    pub accent_rgb: [u8; 3],
    pub summary: &'static str,
    pub variants: &'static [TemplateVariant],
}

pub const TEMPLATES: &[DiagramTemplate] = &[
    DiagramTemplate {
        id: "apache-kafka",
        short_name: "Apache Kafka",
        name: "Apache Kafka",
        vendor: "Apache OSS",
        category: TemplateCategory::Streaming,
        icon: SymbolIcon::Kafka,
        accent_rgb: [79, 70, 229],
        summary: "Event streaming cluster with producers, brokers, schema registry, connectors, and consumers.",
        variants: &[
            TemplateVariant {
                id: "kraft",
                short_label: "KRaft 3.7+",
                label: "Kafka 3.7+ / 4.0 (KRaft - No ZooKeeper)",
                architecture_note: "Built-in KRaft Controller Quorum inside the Kafka cluster (no ZooKeeper).",
            },
            TemplateVariant {
                id: "zookeeper",
                short_label: "ZooKeeper",
                label: "Kafka 2.x / 3.x (Legacy ZooKeeper)",
                architecture_note: "External ZooKeeper ensemble for broker metadata & leader election.",
            },
        ],
    },
    DiagramTemplate {
        id: "confluent-kafka",
        short_name: "Confluent",
        name: "Confluent Kafka",
        vendor: "Confluent",
        category: TemplateCategory::Streaming,
        icon: SymbolIcon::Kafka,
        accent_rgb: [29, 78, 216],
        summary: "Enterprise streaming with Schema Registry, Flink SQL / ksqlDB, and managed connectors.",
        variants: &[
            TemplateVariant {
                id: "cloud",
                short_label: "Cloud Kora",
                label: "Confluent Cloud (Serverless Kora)",
                architecture_note: "Serverless Kora engine, Confluent Cloud Flink SQL, and Fully Managed Connectors.",
            },
            TemplateVariant {
                id: "platform",
                short_label: "Platform",
                label: "Confluent Platform (Self-Managed)",
                architecture_note: "Self-hosted KRaft Brokers with Control Center, ksqlDB, and Schema Registry.",
            },
        ],
    },
    DiagramTemplate {
        id: "redhat-amq-streams",
        short_name: "Red Hat Kafka",
        name: "Red Hat Streams for Apache Kafka",
        vendor: "Red Hat / Strimzi",
        category: TemplateCategory::Streaming,
        icon: SymbolIcon::Kubernetes,
        accent_rgb: [204, 0, 0],
        summary: "Kubernetes-native Kafka on OpenShift managed by the Strimzi Cluster Operator.",
        variants: &[
            TemplateVariant {
                id: "kraft-openshift",
                short_label: "KRaft 2.7+",
                label: "Streams 2.7+ (KRaft NodePools + Cruise Control)",
                architecture_note: "KafkaNodePool CRDs in KRaft mode, Cruise Control rebalancing, and MirrorMaker 2.",
            },
            TemplateVariant {
                id: "zk-openshift",
                short_label: "AMQ 2.x ZK",
                label: "AMQ Streams 2.x (ZooKeeper StatefulSet)",
                architecture_note: "OpenShift operator with separate ZooKeeper StatefulSet & Entity Operator.",
            },
        ],
    },
    DiagramTemplate {
        id: "aws-msk",
        short_name: "AWS MSK",
        name: "AWS MSK (Managed Kafka)",
        vendor: "AWS",
        category: TemplateCategory::Streaming,
        icon: SymbolIcon::AwsMsk,
        accent_rgb: [217, 119, 6],
        summary: "Amazon Managed Streaming for Apache Kafka with Glue, Managed Flink, and S3.",
        variants: &[
            TemplateVariant {
                id: "provisioned-kraft",
                short_label: "KRaft 3.7+",
                label: "MSK Provisioned (KRaft 3.7+)",
                architecture_note: "Multi-AZ KRaft brokers in AWS VPC with Glue Schema Registry, MSK Connect & Flink.",
            },
            TemplateVariant {
                id: "serverless",
                short_label: "Serverless",
                label: "MSK Serverless (Auto-Scaling)",
                architecture_note: "Zero broker management with automatic partition scaling, IAM auth, and Lambda.",
            },
            TemplateVariant {
                id: "provisioned-zk",
                short_label: "Legacy ZK",
                label: "MSK Provisioned (Legacy ZooKeeper)",
                architecture_note: "Classic Provisioned MSK cluster with AWS-managed ZooKeeper and MSK Connect.",
            },
        ],
    },
    DiagramTemplate {
        id: "azure-eventhubs-kafka",
        short_name: "Azure EventHubs",
        name: "Azure Event Hubs (Kafka API)",
        vendor: "Azure",
        category: TemplateCategory::Streaming,
        icon: SymbolIcon::AzureEventHubs,
        accent_rgb: [0, 120, 212],
        summary: "Kafka-compatible ingestion on Azure Event Hubs with Capture to Data Lake & Functions.",
        variants: &[
            TemplateVariant {
                id: "premium",
                short_label: "Premium",
                label: "Event Hubs Premium / Dedicated",
                architecture_note: "Dedicated Kafka endpoint with Schema Registry, Capture to Data Lake, and Functions.",
            },
        ],
    },
    DiagramTemplate {
        id: "cloud-microservices",
        short_name: "Microservices",
        name: "Cloud Microservices & API",
        vendor: "Multi-Cloud",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::Microservice,
        accent_rgb: [15, 118, 110],
        summary: "API Gateway routing traffic to scalable microservices, cache, event bus, and DB.",
        variants: &[
            TemplateVariant {
                id: "event-driven",
                short_label: "Event-Driven",
                label: "Event-Driven (API GW + Kafka)",
                architecture_note: "API Gateway routes requests to services publishing async events via Kafka.",
            },
            TemplateVariant {
                id: "sync-rest",
                short_label: "Sync REST",
                label: "Synchronous REST / gRPC",
                architecture_note: "Direct API Gateway -> Services -> Redis Cache + PostgreSQL.",
            },
        ],
    },
    DiagramTemplate {
        id: "ai-rag-pipeline",
        short_name: "AI / RAG Agent",
        name: "Enterprise AI / RAG Agent",
        vendor: "AWS / Azure",
        category: TemplateCategory::AiData,
        icon: SymbolIcon::AwsBedrock,
        accent_rgb: [124, 58, 237],
        summary: "Retrieval-Augmented Generation pipeline with Vector Search, Knowledge Base, and LLM.",
        variants: &[
            TemplateVariant {
                id: "aws-bedrock",
                short_label: "AWS Bedrock",
                label: "AWS Bedrock + Knowledge Base",
                architecture_note: "User App -> Agent Orchestrator -> Amazon Bedrock + Vector Store + S3.",
            },
            TemplateVariant {
                id: "azure-openai",
                short_label: "Azure OpenAI",
                label: "Azure OpenAI + AI Search",
                architecture_note: "Enterprise User -> AI Orchestrator -> Azure OpenAI + Azure AI Search + Blob.",
            },
        ],
    },
    DiagramTemplate {
        id: "cicd-gitops",
        short_name: "CI/CD GitOps",
        name: "CI/CD & GitOps Pipeline",
        vendor: "GitHub / K8s",
        category: TemplateCategory::DevOps,
        icon: SymbolIcon::CiCd,
        accent_rgb: [5, 150, 105],
        summary: "Automated build, security scan, container registry push, and Kubernetes rollout.",
        variants: &[
            TemplateVariant {
                id: "k8s-gitops",
                short_label: "K8s GitOps",
                label: "GitHub Actions -> Kubernetes",
                architecture_note: "Git push triggers CI build, Docker image push, and Kubernetes rollout.",
            },
        ],
    },
];

struct Builder<'a> {
    scene: &'a mut SceneGraph,
    ox: f32,
    oy: f32,
    section_count: i32,
    created_nodes: Vec<NodeId>,
}

impl<'a> Builder<'a> {
    fn new(scene: &'a mut SceneGraph, ox: f32, oy: f32) -> Self {
        Self {
            scene,
            ox,
            oy,
            section_count: 0,
            created_nodes: Vec::new(),
        }
    }

    fn section(&mut self, title: &str, x: f32, y: f32, w: f32, h: f32, stroke: ColorRgba) -> NodeId {
        let id = self.scene.allocate_id();
        let mut n = Node::new_shape(
            id,
            title,
            Rect::new(self.ox + x, self.oy + y, w, h),
            ShapeKind::Section,
        );
        n.style.stroke = stroke;
        n.style.fill = ColorRgba::new(stroke.r, stroke.g, stroke.b, 0.07);
        n.style.border_style = BorderStyle::Dashed;
        self.section_count += 1;
        n.z_index = -100 + self.section_count * 10;
        self.scene.insert_node(n);
        self.created_nodes.push(id);
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn node(
        &mut self,
        title: &str,
        body: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        shape: ShapeKind,
        icon: Option<SymbolIcon>,
        stroke: ColorRgba,
        parent: NodeId,
    ) -> NodeId {
        let id = self.scene.allocate_id();
        let mut n = Node::new_shape(id, title, Rect::new(self.ox + x, self.oy + y, w, h), shape);
        n.body = body.to_string();
        n.icon = icon;
        n.style.stroke = stroke;
        n.parent_id = Some(parent);
        n.z_index = 10 + self.created_nodes.len() as i32;
        self.scene.insert_node(n);
        self.created_nodes.push(id);
        id
    }

    fn set_instances(&mut self, id: NodeId, count: u16) {
        if let Some(n) = self.scene.get_node_mut(id) {
            n.instance_count = count.clamp(1, 99);
        }
    }

    fn edge(
        &mut self,
        src: NodeId,
        dst: NodeId,
        label: &str,
        color: ColorRgba,
        arrow: EdgeArrowStyle,
    ) {
        let id = self.scene.allocate_id();
        let mut e = Edge::new_bezier(id, src, dst);
        e.kind = EdgeKind::SmoothStep;
        e.arrow = arrow;
        e.label = label.to_string();
        e.stroke = color;
        e.stroke_width = 2.0;
        e.animation = EdgeAnimation::None;
        e.hit_effect = NodeHitEffect::None;
        self.scene.insert_edge(e);
    }
}

/// Inserts the chosen template + variant into `scene` at `(origin_x, origin_y)` with static edges
/// (no animations or hit effects), strict Tier Section layer organization, and configurable instance counts.
/// Returns the list of newly created `NodeId`s so the caller can select or fit-view them.
pub fn instantiate_template(
    scene: &mut SceneGraph,
    template_id: &str,
    variant_id: &str,
    config: TemplateConfig,
    origin_x: f32,
    origin_y: f32,
) -> Vec<NodeId> {
    let blue = ColorRgba::new(0.23, 0.51, 0.96, 1.0);
    let indigo = ColorRgba::new(0.39, 0.40, 0.95, 1.0);
    let emerald = ColorRgba::new(0.06, 0.72, 0.51, 1.0);
    let amber = ColorRgba::new(0.96, 0.62, 0.04, 1.0);
    let red = ColorRgba::new(0.86, 0.15, 0.15, 1.0);
    let purple = ColorRgba::new(0.58, 0.27, 0.92, 1.0);
    let slate = ColorRgba::new(0.39, 0.45, 0.55, 1.0);

    let pri = config.primary_instances.clamp(1, 99);
    let ctl = config.control_instances.clamp(1, 99);
    let wrk = config.worker_instances.clamp(1, 99);

    // Unified architectural layout grid (zero overlap, zero edge-crossing, generous label gutters)
    const TOP_Y: f32 = 40.0;
    const NW: f32 = 188.0;
    const NH: f32 = 96.0;
    const PAD_X: f32 = 26.0;
    const PAD_TOP: f32 = 56.0;
    const PAD_BOT: f32 = 28.0;
    const COL_GAP: f32 = 104.0;
    const ROW_GAP: f32 = 86.0;
    const SEC_GAP: f32 = 112.0;

    const W1: f32 = PAD_X * 2.0 + NW; // 240.0
    const W2: f32 = PAD_X * 2.0 + NW * 2.0 + COL_GAP; // 532.0
    const H1: f32 = PAD_TOP + NH + PAD_BOT; // 180.0
    const H2: f32 = PAD_TOP + NH * 2.0 + ROW_GAP + PAD_BOT; // 362.0
    const H3: f32 = PAD_TOP + NH * 3.0 + ROW_GAP * 2.0 + PAD_BOT; // 544.0

    // Row Y coordinates
    const R0: f32 = TOP_Y + PAD_TOP; // 96.0
    const R1: f32 = R0 + NH + ROW_GAP; // 278.0
    const R2: f32 = R1 + NH + ROW_GAP; // 460.0
    const RM2: f32 = R0 + (NH + ROW_GAP) * 0.5; // 187.0 (center of 2-row section)

    // Standard 3-tier [W1] -> [W2] -> [W1]
    const X1: f32 = 40.0;
    const X2: f32 = X1 + W1 + SEC_GAP; // 392.0
    const X3_AFTER_W2: f32 = X2 + W2 + SEC_GAP; // 1036.0
    const X3_AFTER_W1: f32 = X2 + W1 + SEC_GAP; // 744.0

    // Column X inside sections
    const C1: f32 = X1 + PAD_X;
    const C2A: f32 = X2 + PAD_X;
    const C2B: f32 = X2 + PAD_X + NW + COL_GAP;
    const C3_W2: f32 = X3_AFTER_W2 + PAD_X;
    const C3_W1: f32 = X3_AFTER_W1 + PAD_X;
    const C3B_W1: f32 = X3_AFTER_W1 + PAD_X + NW + COL_GAP;

    let mut b = Builder::new(scene, origin_x, origin_y);

    match (template_id, variant_id) {
        ("apache-kafka", "zookeeper") => {
            // Hub-centered 3-row layout: Producers -> [ZK / Brokers / Schema] -> [Consumers / Connect -> Warehouse]
            let s1 = b.section("1. Producers", X1, TOP_Y, W1, H3, blue);
            let p1 = b.node("App Producer", "Events / JSON", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            let p2 = b.node("CDC Source", "Debezium / DB", C1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Postgres), blue, s1);

            let s2 = b.section("2. Apache Kafka 2.x/3.x (ZooKeeper)", X2, TOP_Y, W1, H3, indigo);
            let zk = b.node("ZooKeeper Ensemble", "Metadata Quorum", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::ServerNode), amber, s2);
            let brokers = b.node("Kafka Brokers", "Partitions & Replicas", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), indigo, s2);
            let sr = b.node("Schema Registry", "Avro / Protobuf", C2A, R2, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Storage), purple, s2);
            b.set_instances(zk, ctl);
            b.set_instances(brokers, pri);

            let s3 = b.section("3. Consumers & Sinks", X3_AFTER_W1, TOP_Y, W2, H3, emerald);
            let c1 = b.node("Consumer Group", "Real-Time Analytics", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let connect = b.node("Kafka Connect", "Sink Workers", C3_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let c2 = b.node("Data Warehouse", "Sink DB / Lake", C3B_W1, R2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(c1, wrk);
            b.set_instances(connect, wrk);

            b.edge(p1, brokers, "Produce", blue, EdgeArrowStyle::OneWay);
            b.edge(p2, brokers, "CDC Events", blue, EdgeArrowStyle::OneWay);
            b.edge(brokers, zk, "ZK Quorum", amber, EdgeArrowStyle::TwoWay);
            b.edge(brokers, sr, "Schemas", purple, EdgeArrowStyle::TwoWay);
            b.edge(brokers, c1, "Consume", indigo, EdgeArrowStyle::OneWay);
            b.edge(brokers, connect, "Topics", emerald, EdgeArrowStyle::OneWay);
            b.edge(connect, c2, "Sink", emerald, EdgeArrowStyle::OneWay);
        }
        ("apache-kafka", _) => {
            // KRaft 3.7+ / 4.0 (No ZooKeeper): clean 3-row hub layout, zero crossing edges
            let s1 = b.section("1. Producers", X1, TOP_Y, W1, H3, blue);
            let p1 = b.node("Microservices", "Order / Click Events", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            let p2 = b.node("IoT / Edge", "Telemetry Stream", C1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, s1);

            let s2 = b.section("2. Apache Kafka 3.7+ / 4.0 (KRaft)", X2, TOP_Y, W1, H3, indigo);
            let kraft = b.node("KRaft Controllers", "Raft Metadata Quorum", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Lock), emerald, s2);
            let brokers = b.node("Kafka Brokers", "KRaft Partition Leaders", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), indigo, s2);
            let sr = b.node("Schema Registry", "Avro / JSON Schema", C2A, R2, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Storage), purple, s2);
            b.set_instances(kraft, ctl);
            b.set_instances(brokers, pri);

            let s3 = b.section("3. Consumers & Sinks", X3_AFTER_W1, TOP_Y, W2, H3, emerald);
            let c1 = b.node("Consumer Group", "Stream Processors", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let connect = b.node("Kafka Connect", "Sink / Source Tasks", C3_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let c2 = b.node("Analytics Store", "Postgres / ClickHouse", C3B_W1, R2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(c1, wrk);
            b.set_instances(connect, wrk);

            b.edge(p1, brokers, "Produce", blue, EdgeArrowStyle::OneWay);
            b.edge(p2, brokers, "Telemetry", blue, EdgeArrowStyle::OneWay);
            b.edge(kraft, brokers, "KRaft Log", emerald, EdgeArrowStyle::TwoWay);
            b.edge(brokers, sr, "Schemas", purple, EdgeArrowStyle::TwoWay);
            b.edge(brokers, c1, "Consume", indigo, EdgeArrowStyle::OneWay);
            b.edge(brokers, connect, "Topics", emerald, EdgeArrowStyle::OneWay);
            b.edge(connect, c2, "Batch Sink", emerald, EdgeArrowStyle::OneWay);
        }
        ("confluent-kafka", "platform") => {
            let s1 = b.section("1. Producers", X1, TOP_Y, W1, H3, blue);
            let p1 = b.node("App Producers", "Services & APIs", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. Confluent Platform (Self-Managed)", X2, TOP_Y, W2, H3, blue);
            let cc = b.node("Control Center", "Monitoring & Ops", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Monitor), purple, s2);
            let brokers = b.node("Confluent Server", "KRaft + Tiered Storage", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), blue, s2);
            let sr = b.node("Schema Registry", "Data Contracts", C2A, R2, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Lock), purple, s2);
            let ksql = b.node("ksqlDB / Connect", "SQL Stream Processing", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            b.set_instances(brokers, pri);
            b.set_instances(sr, ctl.min(3));
            b.set_instances(ksql, wrk);

            let s3 = b.section("3. Consumers & Sinks", X3_AFTER_W2, TOP_Y, W1, H3, emerald);
            let c1 = b.node("Consumer Apps", "Downstream Services", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let db = b.node("Enterprise DB", "Postgres / Snowflake", C3_W2, R2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(c1, wrk);

            b.edge(p1, brokers, "Produce", blue, EdgeArrowStyle::OneWay);
            b.edge(brokers, cc, "Metrics", purple, EdgeArrowStyle::OneWay);
            b.edge(brokers, sr, "Contracts", purple, EdgeArrowStyle::TwoWay);
            b.edge(brokers, ksql, "Topics", indigo, EdgeArrowStyle::OneWay);
            b.edge(ksql, c1, "Enriched", emerald, EdgeArrowStyle::OneWay);
            b.edge(ksql, db, "JDBC Sink", emerald, EdgeArrowStyle::OneWay);
        }
        ("confluent-kafka", _) => {
            // Confluent Cloud (Serverless Kora)
            let s1 = b.section("1. Sources", X1, TOP_Y, W1, H2, blue);
            let p1 = b.node("App & SaaS", "Producers / Webhooks", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, s1);

            let s2 = b.section("2. Confluent Cloud (Kora Serverless)", X2, TOP_Y, W2, H2, blue);
            let sr = b.node("Stream Governance", "Schema + Data Catalog", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Lock), purple, s2);
            let kora = b.node("Kora Cluster", "Elastic Compute + S3", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), blue, s2);
            let flink = b.node("Confluent Flink", "Serverless Flink SQL", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, s2);
            let conn = b.node("Managed Connect", "Zero-Ops Connectors", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            b.set_instances(kora, pri);
            b.set_instances(conn, wrk);

            let s3 = b.section("3. Apps & Data Lake", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let c1 = b.node("Real-Time Apps", "Consumers / AI Agents", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let lake = b.node("Cloud Data Lake", "Iceberg / S3 / BQ", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);
            b.set_instances(c1, wrk);

            b.edge(p1, kora, "TLS / SASL", blue, EdgeArrowStyle::OneWay);
            b.edge(kora, sr, "Governance", purple, EdgeArrowStyle::TwoWay);
            b.edge(kora, flink, "Topics", indigo, EdgeArrowStyle::TwoWay);
            b.edge(kora, conn, "Sink Stream", emerald, EdgeArrowStyle::OneWay);
            b.edge(flink, c1, "Aggregated", indigo, EdgeArrowStyle::OneWay);
            b.edge(conn, lake, "Tableflow", emerald, EdgeArrowStyle::OneWay);
        }
        ("redhat-amq-streams", "zk-openshift") => {
            let s1 = b.section("1. OpenShift Producers", X1, TOP_Y, W1, H3, red);
            let p1 = b.node("OpenShift Apps", "Quarkus / Spring", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s1);

            let s2 = b.section("2. OpenShift AMQ Streams 2.x (ZK)", X2, TOP_Y, W2, H3, red);
            let op = b.node("Cluster Operator", "Strimzi Reconciler", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Kubernetes), red, s2);
            let zk = b.node("ZooKeeper Pods", "StatefulSet Quorum", C2B, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::ServerNode), amber, s2);
            let brokers = b.node("Kafka Brokers", "StatefulSet + PVC", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), red, s2);
            let ent = b.node("Entity Operator", "Topic & User Ops", C2B, R2, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Microservice), slate, s2);
            b.set_instances(zk, ctl);
            b.set_instances(brokers, pri);

            let s3 = b.section("3. Consumers", X3_AFTER_W2, TOP_Y, W1, H3, emerald);
            let c1 = b.node("Consumers", "Quarkus / Microservices", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(c1, wrk);

            b.edge(p1, brokers, "Produce", red, EdgeArrowStyle::OneWay);
            b.edge(op, zk, "Manage ZK", slate, EdgeArrowStyle::OneWay);
            b.edge(op, brokers, "Reconcile", slate, EdgeArrowStyle::OneWay);
            b.edge(brokers, zk, "ZK Quorum", amber, EdgeArrowStyle::TwoWay);
            b.edge(ent, brokers, "Topics/ACLs", slate, EdgeArrowStyle::OneWay);
            b.edge(brokers, c1, "Consume", emerald, EdgeArrowStyle::OneWay);
        }
        ("redhat-amq-streams", _) => {
            // Streams 2.7+ KRaft NodePools on OpenShift (zero crossing!)
            let s1 = b.section("1. OpenShift Producers", X1, TOP_Y, W1, H3, red);
            let p1 = b.node("OpenShift Apps", "Producers", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s1);

            let s2 = b.section("2. OpenShift Streams 2.7+ (KRaft)", X2, TOP_Y, W1, H3, red);
            let op = b.node("Strimzi Operator", "KafkaNodePool CRDs", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Kubernetes), red, s2);
            let brokers = b.node("KRaft NodePools", "Controller + Brokers", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), red, s2);
            let cc = b.node("Cruise Control", "Auto Rebalance", C2A, R2, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::LoadBalancer), purple, s2);
            b.set_instances(brokers, pri);

            let s3 = b.section("3. Consumers & DR", X3_AFTER_W1, TOP_Y, W2, H3, emerald);
            let c1 = b.node("Consumers", "Quarkus / Services", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let mm2 = b.node("MirrorMaker 2", "Cross-Cluster Sync", C3_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s3);
            let dr = b.node("DR Cluster", "Secondary OpenShift", C3B_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), slate, s3);
            b.set_instances(c1, wrk);
            b.set_instances(mm2, wrk);

            b.edge(p1, brokers, "Produce", red, EdgeArrowStyle::OneWay);
            b.edge(op, brokers, "Reconcile", slate, EdgeArrowStyle::OneWay);
            b.edge(cc, brokers, "Rebalance", purple, EdgeArrowStyle::TwoWay);
            b.edge(brokers, c1, "Consume", emerald, EdgeArrowStyle::OneWay);
            b.edge(brokers, mm2, "Replicate", red, EdgeArrowStyle::OneWay);
            b.edge(mm2, dr, "Async DR", slate, EdgeArrowStyle::OneWay);
        }
        ("aws-msk", "serverless") => {
            let s1 = b.section("1. AWS Producers", X1, TOP_Y, W1, H2, amber);
            let p1 = b.node("AWS Producers", "API GW / ECS / Lambda", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), amber, s1);

            let s2 = b.section("2. AWS VPC (MSK Serverless)", X2, TOP_Y, W2, H2, amber);
            let msk = b.node("MSK Serverless", "Auto-Scale + IAM Auth", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsMsk), amber, s2);
            let lam = b.node("AWS Lambda", "Event Source Mapping", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), amber, s2);
            let flink = b.node("Managed Flink", "Real-Time SQL / Java", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, s2);
            b.set_instances(lam, wrk);
            b.set_instances(flink, wrk);

            let s3 = b.section("3. Storage & Lake", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let s3_node = b.node("Amazon S3", "Iceberg Data Lake", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);

            b.edge(p1, msk, "IAM Auth", amber, EdgeArrowStyle::OneWay);
            b.edge(msk, lam, "Trigger", amber, EdgeArrowStyle::OneWay);
            b.edge(msk, flink, "Stream", indigo, EdgeArrowStyle::OneWay);
            b.edge(lam, s3_node, "Archive", emerald, EdgeArrowStyle::OneWay);
            b.edge(flink, s3_node, "Parquet", emerald, EdgeArrowStyle::OneWay);
        }
        ("aws-msk", "provisioned-zk") => {
            let s1 = b.section("1. AWS Producers", X1, TOP_Y, W1, H2, amber);
            let p1 = b.node("Producers", "EC2 / EKS Services", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsEc2), amber, s1);

            let s2 = b.section("2. AWS VPC (MSK Provisioned - ZK)", X2, TOP_Y, W2, H2, amber);
            let zk = b.node("Managed ZooKeeper", "AWS Quorum Nodes", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::ServerNode), slate, s2);
            let msk = b.node("MSK Brokers", "Multi-AZ Provisioned", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsMsk), amber, s2);
            let conn = b.node("MSK Connect", "Managed Connect", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            b.set_instances(zk, ctl);
            b.set_instances(msk, pri);
            b.set_instances(conn, wrk);

            let s3 = b.section("3. Storage & Lake", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let s3_node = b.node("Amazon S3", "Data Lake Sink", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);

            b.edge(p1, msk, "Produce", amber, EdgeArrowStyle::OneWay);
            b.edge(msk, zk, "Metadata", slate, EdgeArrowStyle::TwoWay);
            b.edge(msk, conn, "Topics", amber, EdgeArrowStyle::OneWay);
            b.edge(conn, s3_node, "S3 Sink", emerald, EdgeArrowStyle::OneWay);
        }
        ("aws-msk", _) => {
            // MSK Provisioned (KRaft 3.7+)
            let s1 = b.section("1. AWS Producers", X1, TOP_Y, W1, H2, amber);
            let p1 = b.node("Producers", "EKS / EC2 / API GW", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), amber, s1);

            let s2 = b.section("2. AWS VPC (MSK KRaft 3.7+)", X2, TOP_Y, W2, H2, amber);
            let glue = b.node("Glue Schema Reg", "Avro / Protobuf", C2A, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::AwsGlue), purple, s2);
            let msk = b.node("MSK KRaft Cluster", "Multi-AZ + Tiered", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsMsk), amber, s2);
            let flink = b.node("Managed Flink", "Stateful Stream App", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, s2);
            let conn = b.node("MSK Connect", "Sink Connectors", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            b.set_instances(msk, pri);
            b.set_instances(flink, wrk);
            b.set_instances(conn, wrk);

            let s3 = b.section("3. Storage & Analytics", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let s3_node = b.node("Amazon S3", "Data Lake / Athena", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);

            b.edge(p1, msk, "Produce", amber, EdgeArrowStyle::OneWay);
            b.edge(msk, glue, "Schemas", purple, EdgeArrowStyle::TwoWay);
            b.edge(msk, flink, "Stream", indigo, EdgeArrowStyle::OneWay);
            b.edge(msk, conn, "Topics", amber, EdgeArrowStyle::OneWay);
            b.edge(flink, s3_node, "Curated", indigo, EdgeArrowStyle::OneWay);
            b.edge(conn, s3_node, "Raw Sink", emerald, EdgeArrowStyle::OneWay);
        }
        ("azure-eventhubs-kafka", _) => {
            let s1 = b.section("1. Kafka Producers", X1, TOP_Y, W1, H2, blue);
            let p1 = b.node("Kafka Clients", "Standard Kafka API", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. Azure Event Hubs (Kafka API)", X2, TOP_Y, W2, H2, blue);
            let eh = b.node("Event Hubs", "Kafka Endpoint", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureEventHubs), blue, s2);
            let fn_node = b.node("Azure Functions", "Event Consumers", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureFunctions), indigo, s2);
            let lake = b.node("Data Lake Gen2", "Auto Capture", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AzureDataLake), emerald, s2);
            b.set_instances(eh, pri);
            b.set_instances(fn_node, wrk);

            let s3 = b.section("3. Serving Layer", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("Azure Cosmos DB", "Serving Store", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AzureCosmosDb), emerald, s3);

            b.edge(p1, eh, "Kafka API", blue, EdgeArrowStyle::OneWay);
            b.edge(eh, fn_node, "Consume", indigo, EdgeArrowStyle::OneWay);
            b.edge(eh, lake, "Capture", emerald, EdgeArrowStyle::OneWay);
            b.edge(fn_node, db, "Upsert", emerald, EdgeArrowStyle::OneWay);
        }
        ("cloud-microservices", "sync-rest") => {
            let s1 = b.section("1. Edge & Clients", X1, TOP_Y, W1, H2, blue);
            let users = b.node("Web / Mobile", "Clients", C1, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Users), blue, s1);
            let gw = b.node("API Gateway", "Auth & Rate Limit", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), indigo, s1);

            let s2 = b.section("2. Kubernetes Services", X2, TOP_Y, W1, H2, indigo);
            let s1_svc = b.node("Order Service", "REST / gRPC", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s2);
            let s2_svc = b.node("User Service", "REST / gRPC", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s2);
            b.set_instances(s1_svc, pri);
            b.set_instances(s2_svc, wrk);

            let s3 = b.section("3. Data & Cache", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let redis = b.node("Redis Cache", "Hot Reads", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s3);
            let db = b.node("PostgreSQL", "Primary DB", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(db, ctl);

            b.edge(users, gw, "HTTPS", blue, EdgeArrowStyle::OneWay);
            b.edge(gw, s1_svc, "/orders", indigo, EdgeArrowStyle::OneWay);
            b.edge(gw, s2_svc, "/users", indigo, EdgeArrowStyle::OneWay);
            b.edge(s1_svc, redis, "Cache", red, EdgeArrowStyle::TwoWay);
            b.edge(s1_svc, db, "SQL", emerald, EdgeArrowStyle::OneWay);
            b.edge(s2_svc, db, "SQL", emerald, EdgeArrowStyle::OneWay);
        }
        ("cloud-microservices", _) => {
            let s1 = b.section("1. Edge & Gateway", X1, TOP_Y, W1, H2, blue);
            let users = b.node("Clients", "Web & Mobile", C1, R0, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::Users), blue, s1);
            let gw = b.node("API Gateway", "Load Balancer", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), indigo, s1);

            let s2 = b.section("2. Microservices & Event Bus", X2, TOP_Y, W2, H2, indigo);
            let svc1 = b.node("Order Service", "Producer", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s2);
            let svc2 = b.node("Payment Service", "Producer", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s2);
            let kafka = b.node("Apache Kafka", "Event Backbone", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), purple, s2);
            b.set_instances(svc1, pri);
            b.set_instances(svc2, wrk);
            b.set_instances(kafka, pri);

            let s3 = b.section("3. Persistence", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("PostgreSQL", "Read/Write Store", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(db, ctl);

            b.edge(users, gw, "HTTPS", blue, EdgeArrowStyle::OneWay);
            b.edge(gw, svc1, "Orders", indigo, EdgeArrowStyle::OneWay);
            b.edge(gw, svc2, "Payments", indigo, EdgeArrowStyle::OneWay);
            b.edge(svc1, kafka, "OrderCreated", purple, EdgeArrowStyle::OneWay);
            b.edge(svc2, kafka, "Paid", purple, EdgeArrowStyle::OneWay);
            b.edge(kafka, db, "Persist", emerald, EdgeArrowStyle::OneWay);
        }
        ("ai-rag-pipeline", "azure-openai") => {
            let s1 = b.section("1. Client", X1, TOP_Y, W1, H2, blue);
            let user = b.node("Enterprise User", "Web / Teams", C1, RM2, NW, NH, ShapeKind::RoundedRect, Some(SymbolIcon::MsTeams), blue, s1);

            let s2 = b.section("2. Azure AI RAG Pipeline", X2, TOP_Y, W2, H2, indigo);
            let orch = b.node("AI Orchestrator", "Prompt + Guardrails", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s2);
            let search = b.node("Azure AI Search", "Hybrid Vector Index", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureAiSearch), emerald, s2);
            let llm = b.node("Azure OpenAI", "GPT-4o / Embeddings", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureOpenAi), purple, s2);
            b.set_instances(orch, pri);
            b.set_instances(search, ctl);
            b.set_instances(llm, wrk);

            let s3 = b.section("3. Knowledge Source", X3_AFTER_W2, TOP_Y, W1, H2, blue);
            let blob = b.node("Azure Blob", "PDF / Docs Source", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AzureBlob), blue, s3);

            b.edge(user, orch, "Prompt", blue, EdgeArrowStyle::TwoWay);
            b.edge(orch, search, "Top-K", emerald, EdgeArrowStyle::TwoWay);
            b.edge(orch, llm, "Generate", purple, EdgeArrowStyle::TwoWay);
            b.edge(blob, search, "Index", blue, EdgeArrowStyle::OneWay);
        }
        ("ai-rag-pipeline", _) => {
            let s1 = b.section("1. Client", X1, TOP_Y, W1, H2, blue);
            let user = b.node("User App", "Chat / Copilot UI", C1, RM2, NW, NH, ShapeKind::BrowserWindow, Some(SymbolIcon::Users), blue, s1);

            let s2 = b.section("2. AWS Bedrock RAG Pipeline", X2, TOP_Y, W2, H2, amber);
            let orch = b.node("Agent Orchestrator", "Lambda / ECS", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), amber, s2);
            let kb = b.node("Vector Store", "OpenSearch / pgvec", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            let llm = b.node("Amazon Bedrock", "Foundation Models", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsBedrock), purple, s2);
            b.set_instances(orch, pri);
            b.set_instances(kb, ctl);
            b.set_instances(llm, wrk);

            let s3 = b.section("3. Knowledge Base", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let s3_kb = b.node("S3 Knowledge Base", "Documents", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);

            b.edge(user, orch, "Prompt", blue, EdgeArrowStyle::TwoWay);
            b.edge(orch, kb, "Search", emerald, EdgeArrowStyle::TwoWay);
            b.edge(orch, llm, "Invoke", purple, EdgeArrowStyle::TwoWay);
            b.edge(s3_kb, kb, "Embed", emerald, EdgeArrowStyle::OneWay);
        }
        _ => {
            // CI/CD & GitOps (3 aligned single-row Tier Sections)
            let s1 = b.section("1. Source", X1, TOP_Y, W1, H1, blue);
            let git = b.node("GitHub Repo", "PR & Main Branch", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::GitHub), slate, s1);

            let s2 = b.section("2. Build & Registry", X2, TOP_Y, W2, H1, indigo);
            let ci = b.node("CI/CD Pipeline", "Build, Test & Scan", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::CiCd), indigo, s2);
            let reg = b.node("Container Registry", "Signed Images", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Docker), blue, s2);
            b.set_instances(ci, pri);

            let s3 = b.section("3. Deployment", X3_AFTER_W2, TOP_Y, W1, H1, emerald);
            let k8s = b.node("Kubernetes", "GitOps Rollout", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), emerald, s3);
            b.set_instances(k8s, wrk);

            b.edge(git, ci, "Trigger", indigo, EdgeArrowStyle::OneWay);
            b.edge(ci, reg, "Push Image", blue, EdgeArrowStyle::OneWay);
            b.edge(reg, k8s, "Deploy", emerald, EdgeArrowStyle::OneWay);
        }
    }

    b.created_nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: Rect, b: Rect) -> bool {
        a.x < b.right() && a.right() > b.x && a.y < b.bottom() && a.bottom() > b.y
    }

    fn segment_hits_rect_interior(a: rustflow_core::Point, b: rustflow_core::Point, r: Rect) -> bool {
        let inset = Rect::new(r.x + 2.0, r.y + 2.0, (r.width - 4.0).max(1.0), (r.height - 4.0).max(1.0));
        // Sample along the segment (orthogonal / smoothstep segments are fast & exact)
        let steps = 24;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px = a.x + (b.x - a.x) * t;
            let py = a.y + (b.y - a.y) * t;
            if px > inset.x && px < inset.right() && py > inset.y && py < inset.bottom() {
                return true;
            }
        }
        false
    }

    #[test]
    fn all_templates_and_variants_instantiate_cleanly_with_distinct_kafka_designs() {
        let cfg = TemplateConfig {
            primary_instances: 5,
            control_instances: 3,
            worker_instances: 4,
        };
        for tpl in TEMPLATES {
            assert!(!tpl.variants.is_empty(), "template {} has no variants", tpl.id);
            for var in tpl.variants {
                let mut scene = SceneGraph::new();
                let created = instantiate_template(&mut scene, tpl.id, var.id, cfg, 100.0, 200.0);
                assert!(
                    created.len() >= 4,
                    "template {}/{} created too few nodes: {}",
                    tpl.id,
                    var.id,
                    created.len()
                );
                assert!(
                    !scene.edges().is_empty(),
                    "template {}/{} created no edges",
                    tpl.id,
                    var.id
                );
                let sections: Vec<&Node> = scene.nodes().iter().filter(|n| n.is_section).collect();
                let children: Vec<&Node> = scene.nodes().iter().filter(|n| !n.is_section).collect();
                assert!(sections.len() >= 3, "template {}/{} should have 3 tier sections", tpl.id, var.id);

                for edge in scene.edges() {
                    assert!(scene.nodes().iter().any(|n| n.id == edge.source_node));
                    assert!(scene.nodes().iter().any(|n| n.id == edge.target_node));
                    assert!(
                        matches!(edge.animation, EdgeAnimation::None),
                        "template {}/{} must not have edge animation",
                        tpl.id,
                        var.id
                    );
                    assert!(
                        matches!(edge.hit_effect, NodeHitEffect::None),
                        "template {}/{} must not have hit effect",
                        tpl.id,
                        var.id
                    );
                    // Verify the rendered edge path NEVER crosses through any third-party symbol
                    let pts = rustflow_renderer::tessellate_edge_path(&scene, edge);
                    for seg in pts.windows(2) {
                        for other in &children {
                            if other.id == edge.source_node || other.id == edge.target_node {
                                continue;
                            }
                            assert!(
                                !segment_hits_rect_interior(seg[0], seg[1], other.bounds),
                                "template {}/{} edge '{}' crosses over symbol '{}'",
                                tpl.id,
                                var.id,
                                edge.label,
                                other.title
                            );
                        }
                    }
                }

                // Sections must never overlap each other
                for i in 0..sections.len() {
                    for j in (i + 1)..sections.len() {
                        assert!(
                            !rects_overlap(sections[i].bounds, sections[j].bounds),
                            "template {}/{} sections '{}' and '{}' overlap",
                            tpl.id,
                            var.id,
                            sections[i].title,
                            sections[j].title
                        );
                    }
                }

                // Every non-section node must belong to a Section, stay strictly inside with margins, and never overlap siblings
                for node in &children {
                    assert!(
                        !node.flow_rule.enabled,
                        "template {}/{} must not enable linked flow rules",
                        tpl.id,
                        var.id
                    );
                    let pid = node.parent_id.unwrap_or_else(|| {
                        panic!("template {}/{} node '{}' is missing parent section", tpl.id, var.id, node.title)
                    });
                    let sec = scene.get_node(pid).expect("parent section must exist");
                    assert!(sec.is_section, "parent of '{}' must be a section", node.title);
                    assert!(
                        node.bounds.x >= sec.bounds.x + 16.0
                            && node.bounds.right() <= sec.bounds.right() - 16.0
                            && node.bounds.y >= sec.bounds.y + 40.0
                            && node.bounds.bottom() <= sec.bounds.bottom() - 16.0,
                        "template {}/{} node '{}' exceeds section '{}' padding",
                        tpl.id,
                        var.id,
                        node.title,
                        sec.title
                    );
                }
                for i in 0..children.len() {
                    for j in (i + 1)..children.len() {
                        assert!(
                            !rects_overlap(children[i].bounds, children[j].bounds),
                            "template {}/{} nodes '{}' and '{}' overlap",
                            tpl.id,
                            var.id,
                            children[i].title,
                            children[j].title
                        );
                    }
                }
            }
        }

        let mut kraft_scene = SceneGraph::new();
        instantiate_template(&mut kraft_scene, "apache-kafka", "kraft", cfg, 0.0, 0.0);
        let kraft_labels: Vec<&str> = kraft_scene.nodes().iter().map(|n| n.title.as_str()).collect();
        assert!(kraft_labels.iter().any(|l| l.contains("KRaft Controller")));
        assert!(!kraft_labels.iter().any(|l| l.contains("ZooKeeper Ensemble")));
        assert!(kraft_scene
            .nodes()
            .iter()
            .any(|n| n.title == "Kafka Brokers" && n.instance_count == 5));
        assert!(kraft_scene
            .nodes()
            .iter()
            .any(|n| n.title == "KRaft Controllers" && n.instance_count == 3));
        assert!(kraft_scene
            .nodes()
            .iter()
            .any(|n| n.title == "Consumer Group" && n.instance_count == 4));

        let mut zk_scene = SceneGraph::new();
        instantiate_template(&mut zk_scene, "apache-kafka", "zookeeper", cfg, 0.0, 0.0);
        let zk_labels: Vec<&str> = zk_scene.nodes().iter().map(|n| n.title.as_str()).collect();
        assert!(zk_labels.iter().any(|l| l.contains("ZooKeeper Ensemble")));
    }
}
