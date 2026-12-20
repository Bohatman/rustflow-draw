use rustflow_core::{
    BorderStyle, ColorRgba, Edge, EdgeAnimation, EdgeArrowStyle, EdgeKind, FlowDispatchMode, Node,
    NodeFlowRule, NodeHitEffect, NodeId, Rect, SceneGraph, ShapeKind, SymbolIcon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateCategory {
    All,
    Streaming,
    Cloud,
    AiData,
    DevOps,
}

impl TemplateCategory {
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
    pub label: &'static str,
    pub architecture_note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct DiagramTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub vendor: &'static str,
    pub category: TemplateCategory,
    pub summary: &'static str,
    pub variants: &'static [TemplateVariant],
}

pub const TEMPLATES: &[DiagramTemplate] = &[
    DiagramTemplate {
        id: "apache-kafka",
        name: "Apache Kafka",
        vendor: "Apache Open Source",
        category: TemplateCategory::Streaming,
        summary: "Event streaming cluster with producers, brokers, schema registry, connectors, and consumer groups.",
        variants: &[
            TemplateVariant {
                id: "kraft",
                label: "Kafka 3.7+ / 4.0 (KRaft - No ZooKeeper)",
                architecture_note: "Uses built-in KRaft Controller Quorum inside the Kafka cluster (ZooKeeper removed).",
            },
            TemplateVariant {
                id: "zookeeper",
                label: "Kafka 2.x / 3.x (Legacy ZooKeeper)",
                architecture_note: "Includes external 3-node Apache ZooKeeper ensemble for broker metadata & leader election.",
            },
        ],
    },
    DiagramTemplate {
        id: "confluent-kafka",
        name: "Confluent Kafka",
        vendor: "Confluent",
        category: TemplateCategory::Streaming,
        summary: "Enterprise streaming with Schema Registry, Flink SQL / ksqlDB stream processing, and managed connectors.",
        variants: &[
            TemplateVariant {
                id: "cloud",
                label: "Confluent Cloud (Serverless Kora)",
                architecture_note: "Cloud-native Kora storage/compute separation, Confluent Cloud Flink SQL, and Fully Managed Connectors.",
            },
            TemplateVariant {
                id: "platform",
                label: "Confluent Platform (Self-Managed)",
                architecture_note: "Self-hosted KRaft Brokers with Confluent Control Center, ksqlDB, Schema Registry, and Kafka Connect.",
            },
        ],
    },
    DiagramTemplate {
        id: "redhat-amq-streams",
        name: "Red Hat Streams for Apache Kafka",
        vendor: "Red Hat / Strimzi",
        category: TemplateCategory::Streaming,
        summary: "Kubernetes-native Kafka on OpenShift managed by the Strimzi Cluster Operator.",
        variants: &[
            TemplateVariant {
                id: "kraft-openshift",
                label: "Streams 2.7+ (KRaft NodePools + Cruise Control)",
                architecture_note: "Uses KafkaNodePool CRDs in KRaft mode, Cruise Control auto-rebalancing, and MirrorMaker 2.",
            },
            TemplateVariant {
                id: "zk-openshift",
                label: "AMQ Streams 2.x (ZooKeeper StatefulSet)",
                architecture_note: "Classic OpenShift operator deployment with separate ZooKeeper StatefulSet & Entity Operator.",
            },
        ],
    },
    DiagramTemplate {
        id: "aws-msk",
        name: "AWS MSK (Managed Kafka)",
        vendor: "AWS",
        category: TemplateCategory::Streaming,
        summary: "Amazon Managed Streaming for Apache Kafka integrated with Glue Schema Registry, Managed Flink, and S3.",
        variants: &[
            TemplateVariant {
                id: "provisioned-kraft",
                label: "MSK Provisioned (KRaft 3.7+)",
                architecture_note: "Dedicated Multi-AZ KRaft brokers inside AWS VPC with Glue Schema Registry, MSK Connect, and Managed Flink.",
            },
            TemplateVariant {
                id: "serverless",
                label: "MSK Serverless (Auto-Scaling)",
                architecture_note: "Zero broker management with automatic partition scaling, IAM auth, and Lambda event source mapping.",
            },
            TemplateVariant {
                id: "provisioned-zk",
                label: "MSK Provisioned (Legacy ZooKeeper)",
                architecture_note: "Classic Provisioned MSK cluster with AWS-managed Apache ZooKeeper nodes and MSK Connect.",
            },
        ],
    },
    DiagramTemplate {
        id: "azure-eventhubs-kafka",
        name: "Azure Event Hubs (Kafka API)",
        vendor: "Microsoft Azure",
        category: TemplateCategory::Streaming,
        summary: "Kafka-compatible ingestion on Azure Event Hubs with Capture to Data Lake and Azure Functions.",
        variants: &[
            TemplateVariant {
                id: "premium",
                label: "Event Hubs Premium / Dedicated",
                architecture_note: "Dedicated Kafka endpoint with built-in Schema Registry, Capture to Data Lake, and Functions consumers.",
            },
        ],
    },
    DiagramTemplate {
        id: "cloud-microservices",
        name: "Cloud Microservices & API",
        vendor: "Multi-Cloud",
        category: TemplateCategory::Cloud,
        summary: "Production API Gateway routing traffic to scalable microservices, cache, and database.",
        variants: &[
            TemplateVariant {
                id: "event-driven",
                label: "Event-Driven (Kafka + Linked Flow)",
                architecture_note: "API Gateway load-balances requests across services with async Kafka events and live hit effects.",
            },
            TemplateVariant {
                id: "sync-rest",
                label: "Synchronous REST / gRPC",
                architecture_note: "Direct Load Balancer -> API Gateway -> Services -> Redis Cache + PostgreSQL.",
            },
        ],
    },
    DiagramTemplate {
        id: "ai-rag-pipeline",
        name: "Enterprise AI / RAG Agent",
        vendor: "AWS / Azure",
        category: TemplateCategory::AiData,
        summary: "Retrieval-Augmented Generation pipeline with Vector Search, Knowledge Base, and LLM Gateway.",
        variants: &[
            TemplateVariant {
                id: "aws-bedrock",
                label: "AWS Bedrock + Knowledge Base",
                architecture_note: "API Gateway -> Agent Orchestrator -> Amazon Bedrock + Vector Store + S3 Documents.",
            },
            TemplateVariant {
                id: "azure-openai",
                label: "Azure OpenAI + AI Search",
                architecture_note: "App Gateway -> Agent Service -> Azure OpenAI + Azure AI Search + Blob Storage.",
            },
        ],
    },
    DiagramTemplate {
        id: "cicd-gitops",
        name: "CI/CD & GitOps Pipeline",
        vendor: "GitHub / Kubernetes",
        category: TemplateCategory::DevOps,
        summary: "Automated build, security scan, container registry push, and Kubernetes GitOps rollout.",
        variants: &[
            TemplateVariant {
                id: "k8s-gitops",
                label: "GitHub Actions -> Kubernetes",
                architecture_note: "Git push triggers CI build, Docker image push, and progressive Staging -> Production rollout.",
            },
        ],
    },
];

struct Builder<'a> {
    scene: &'a mut SceneGraph,
    ox: f32,
    oy: f32,
    created_nodes: Vec<NodeId>,
}

impl<'a> Builder<'a> {
    fn new(scene: &'a mut SceneGraph, ox: f32, oy: f32) -> Self {
        Self {
            scene,
            ox,
            oy,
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
        n.style.fill = ColorRgba::new(stroke.r, stroke.g, stroke.b, 0.08);
        n.style.border_style = BorderStyle::Dashed;
        n.z_index = -10;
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
        parent: Option<NodeId>,
    ) -> NodeId {
        let id = self.scene.allocate_id();
        let mut n = Node::new_shape(id, title, Rect::new(self.ox + x, self.oy + y, w, h), shape);
        n.body = body.to_string();
        n.icon = icon;
        n.style.stroke = stroke;
        n.parent_id = parent;
        n.z_index = 10 + self.created_nodes.len() as i32;
        self.scene.insert_node(n);
        self.created_nodes.push(id);
        id
    }

    fn set_flow_rule(&mut self, id: NodeId, in_count: u32, out_count: u32, dispatch: FlowDispatchMode, mul: f32) {
        if let Some(n) = self.scene.get_node_mut(id) {
            n.flow_rule = NodeFlowRule {
                enabled: true,
                in_count,
                out_count,
                dispatch,
                sync_speed: false,
                out_speed_multiplier: mul,
            };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn edge(
        &mut self,
        src: NodeId,
        dst: NodeId,
        label: &str,
        color: ColorRgba,
        anim: EdgeAnimation,
        hit: NodeHitEffect,
        arrow: EdgeArrowStyle,
    ) {
        let id = self.scene.allocate_id();
        let mut e = Edge::new_bezier(id, src, dst);
        e.kind = EdgeKind::SmoothStep;
        e.arrow = arrow;
        e.label = label.to_string();
        e.stroke = color;
        e.stroke_width = 2.0;
        e.animation = anim;
        e.hit_effect = hit;
        self.scene.insert_edge(e);
    }
}

fn pulse(speed: f32, count: u32, color: ColorRgba) -> EdgeAnimation {
    EdgeAnimation::PulseParticles {
        speed,
        particle_count: count,
        radius: 4.2,
        color,
    }
}

fn packets(speed: f32, count: u32, color: ColorRgba) -> EdgeAnimation {
    EdgeAnimation::DataPackets {
        speed,
        packet_count: count,
        color,
    }
}

fn ants(speed: f32) -> EdgeAnimation {
    EdgeAnimation::MarchingAnts {
        speed,
        dash_length: 9.0,
        gap_length: 6.0,
        reverse: false,
    }
}

/// Inserts the chosen template + variant into `scene` at `(origin_x, origin_y)`.
/// Returns the list of newly created `NodeId`s so the caller can select or fit-view them.
pub fn instantiate_template(
    scene: &mut SceneGraph,
    template_id: &str,
    variant_id: &str,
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

    let mut b = Builder::new(scene, origin_x, origin_y);

    match (template_id, variant_id) {
        ("apache-kafka", "zookeeper") => {
            let sec_prod = b.section("Producers", 40.0, 90.0, 210.0, 270.0, blue);
            let p1 = b.node("App Producer", "Events / JSON", 65.0, 140.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, Some(sec_prod));
            let p2 = b.node("CDC Source", "Debezium / DB", 65.0, 250.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Postgres), blue, Some(sec_prod));

            let sec_cluster = b.section("Apache Kafka 2.x/3.x (ZooKeeper Mode)", 310.0, 40.0, 430.0, 380.0, indigo);
            let zk = b.node("ZooKeeper Ensemble", "3-Node Metadata Quorum", 340.0, 85.0, 185.0, 78.0, ShapeKind::RoundedRect, Some(SymbolIcon::ServerNode), amber, Some(sec_cluster));
            let brokers = b.node("Kafka Brokers", "Partitions & Replicas", 340.0, 200.0, 185.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), indigo, Some(sec_cluster));
            let sr = b.node("Schema Registry", "Avro / Protobuf", 555.0, 85.0, 160.0, 78.0, ShapeKind::RoundedRect, Some(SymbolIcon::Storage), purple, Some(sec_cluster));
            let connect = b.node("Kafka Connect", "Source & Sink Workers", 555.0, 205.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec_cluster));
            b.set_flow_rule(brokers, 1, 1, FlowDispatchMode::Broadcast, 1.2);

            let sec_cons = b.section("Consumers & Sinks", 800.0, 90.0, 220.0, 270.0, emerald);
            let c1 = b.node("Consumer Group A", "Real-Time Analytics", 830.0, 140.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec_cons));
            let c2 = b.node("Data Warehouse", "Sink DB / Lake", 830.0, 250.0, 165.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, Some(sec_cons));

            b.edge(p1, brokers, "Produce", blue, pulse(1.0, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(p2, brokers, "CDC Events", blue, pulse(0.9, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(brokers, zk, "Metadata / Election", amber, ants(28.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(brokers, sr, "Validate", purple, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(brokers, connect, "Stream", emerald, packets(1.1, 2, emerald), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(brokers, c1, "Consume", indigo, packets(1.2, 2, indigo), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(connect, c2, "Sink", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("apache-kafka", _) => {
            // KRaft 3.7+ / 4.0 (No ZooKeeper)
            let sec_prod = b.section("Producers", 40.0, 90.0, 210.0, 270.0, blue);
            let p1 = b.node("Microservices", "Order / Click Events", 65.0, 140.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, Some(sec_prod));
            let p2 = b.node("IoT / Edge", "Telemetry Stream", 65.0, 250.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, Some(sec_prod));

            let sec_cluster = b.section("Apache Kafka 3.7+ / 4.0 (KRaft - No ZooKeeper)", 310.0, 40.0, 440.0, 380.0, indigo);
            let kraft = b.node("KRaft Controllers", "Raft Metadata Quorum", 340.0, 85.0, 185.0, 78.0, ShapeKind::RoundedRect, Some(SymbolIcon::Lock), emerald, Some(sec_cluster));
            let brokers = b.node("Kafka Brokers", "KRaft Partition Leaders", 340.0, 200.0, 185.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), indigo, Some(sec_cluster));
            let sr = b.node("Schema Registry", "Avro / JSON Schema", 560.0, 85.0, 165.0, 78.0, ShapeKind::RoundedRect, Some(SymbolIcon::Storage), purple, Some(sec_cluster));
            let connect = b.node("Kafka Connect", "Sink / Source Tasks", 560.0, 205.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec_cluster));
            b.set_flow_rule(brokers, 1, 1, FlowDispatchMode::Broadcast, 1.2);

            let sec_cons = b.section("Consumers & Sinks", 810.0, 90.0, 220.0, 270.0, emerald);
            let c1 = b.node("Consumer Group", "Stream Processors", 840.0, 140.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec_cons));
            let c2 = b.node("Analytics Store", "Postgres / ClickHouse", 840.0, 250.0, 165.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, Some(sec_cons));

            b.edge(p1, brokers, "Produce", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(p2, brokers, "Telemetry", blue, pulse(0.9, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(kraft, brokers, "KRaft Metadata Log", emerald, ants(30.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(brokers, sr, "Schemas", purple, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(brokers, connect, "Topics", emerald, packets(1.2, 2, emerald), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(brokers, c1, "Consume", indigo, packets(1.2, 2, indigo), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(connect, c2, "Batch Sink", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("confluent-kafka", "platform") => {
            let p1 = b.node("Producers", "Apps & Services", 50.0, 195.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, None);
            let sec = b.section("Confluent Platform (Self-Managed)", 270.0, 40.0, 480.0, 380.0, blue);
            let brokers = b.node("Confluent Server", "KRaft + Tiered Storage", 300.0, 190.0, 185.0, 90.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), blue, Some(sec));
            let cc = b.node("Control Center", "Monitoring & Governance", 300.0, 78.0, 185.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::Monitor), purple, Some(sec));
            let sr = b.node("Schema Registry", "Data Contracts", 535.0, 78.0, 180.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::Lock), purple, Some(sec));
            let ksql = b.node("ksqlDB / Connect", "SQL Stream Processing", 535.0, 195.0, 180.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec));
            let c1 = b.node("Consumer Apps", "Downstream Services", 815.0, 120.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, None);
            let db = b.node("Enterprise DB", "Postgres / Snowflake", 815.0, 245.0, 165.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, None);

            b.edge(p1, brokers, "Produce", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(brokers, cc, "Metrics", purple, ants(26.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
            b.edge(brokers, sr, "Contracts", purple, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(brokers, ksql, "Topics", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(ksql, c1, "Enriched", emerald, packets(1.2, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(ksql, db, "JDBC Sink", emerald, packets(1.0, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("confluent-kafka", _) => {
            // Confluent Cloud (Serverless Kora)
            let p1 = b.node("App & SaaS Sources", "Producers / Webhooks", 50.0, 190.0, 165.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, None);
            let sec = b.section("Confluent Cloud (Kora Serverless Engine)", 275.0, 40.0, 480.0, 360.0, blue);
            let kora = b.node("Kora Cluster", "Elastic Compute + S3 Tier", 305.0, 185.0, 190.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), blue, Some(sec));
            let sr = b.node("Stream Governance", "Schema Registry + Catalog", 305.0, 75.0, 190.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::Lock), purple, Some(sec));
            let flink = b.node("Confluent Flink", "Serverless Flink SQL", 545.0, 105.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, Some(sec));
            let conn = b.node("Managed Connectors", "Zero-Ops Sink/Source", 545.0, 235.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec));
            let c1 = b.node("Real-Time Apps", "Consumers / AI Agents", 820.0, 110.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, None);
            let lake = b.node("Cloud Data Lake", "Iceberg / S3 / BigQuery", 820.0, 235.0, 165.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, None);

            b.edge(p1, kora, "TLS / SASL", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(kora, sr, "Governance", purple, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(kora, flink, "Topics", indigo, packets(1.3, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::TwoWay);
            b.edge(kora, conn, "Sink Stream", emerald, packets(1.2, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(flink, c1, "Aggregated", indigo, packets(1.3, 2, indigo), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(conn, lake, "Tableflow", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("redhat-amq-streams", "zk-openshift") => {
            let p1 = b.node("OpenShift Apps", "Producers", 45.0, 195.0, 155.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, None);
            let sec = b.section("Red Hat OpenShift (AMQ Streams 2.x - ZooKeeper)", 260.0, 40.0, 490.0, 380.0, red);
            let op = b.node("Cluster Operator", "Strimzi CRD Reconciler", 290.0, 80.0, 190.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::Kubernetes), red, Some(sec));
            let zk = b.node("ZooKeeper Pods", "StatefulSet (3 Replicas)", 530.0, 80.0, 190.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::ServerNode), amber, Some(sec));
            let brokers = b.node("Kafka Brokers", "StatefulSet + PVC", 290.0, 210.0, 190.0, 90.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), red, Some(sec));
            let ent = b.node("Entity Operator", "Topic & User Operators", 530.0, 210.0, 190.0, 84.0, ShapeKind::RoundedRect, Some(SymbolIcon::Microservice), slate, Some(sec));
            let c1 = b.node("Consumers", "Quarkus / Spring Boot", 815.0, 195.0, 170.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, None);

            b.edge(p1, brokers, "Produce", red, pulse(1.0, 2, red), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(op, brokers, "Manage", slate, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
            b.edge(op, zk, "Manage", slate, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
            b.edge(brokers, zk, "ZK Quorum", amber, ants(28.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(ent, brokers, "Topics/ACLs", slate, ants(22.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
            b.edge(brokers, c1, "Consume", emerald, packets(1.2, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("redhat-amq-streams", _) => {
            // Streams 2.7+ KRaft NodePools on OpenShift
            let p1 = b.node("OpenShift Apps", "Producers", 45.0, 195.0, 155.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, None);
            let sec = b.section("Red Hat OpenShift (Streams 2.7+ KRaft NodePools)", 260.0, 40.0, 500.0, 380.0, red);
            let op = b.node("Strimzi Operator", "KafkaNodePool CRDs", 290.0, 80.0, 190.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::Kubernetes), red, Some(sec));
            let cc = b.node("Cruise Control", "Auto Rebalance", 535.0, 80.0, 190.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::LoadBalancer), purple, Some(sec));
            let brokers = b.node("KRaft NodePools", "Controller + Broker Pods", 290.0, 210.0, 190.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), red, Some(sec));
            let mm2 = b.node("MirrorMaker 2", "DR / Cross-Cluster Sync", 535.0, 210.0, 190.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(sec));
            let c1 = b.node("Consumers", "Quarkus / Microservices", 825.0, 130.0, 170.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, None);
            let dr = b.node("DR Cluster", "Secondary OpenShift", 825.0, 250.0, 170.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), slate, None);

            b.edge(p1, brokers, "Produce", red, pulse(1.1, 2, red), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(op, brokers, "Reconcile", slate, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
            b.edge(cc, brokers, "Rebalance", purple, ants(26.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(brokers, c1, "Consume", emerald, packets(1.2, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(brokers, mm2, "Replicate", red, packets(1.0, 2, red), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(mm2, dr, "Async DR", slate, packets(1.0, 2, slate), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("aws-msk", "serverless") => {
            let p1 = b.node("AWS Producers", "API GW / ECS / Lambda", 45.0, 185.0, 165.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), amber, None);
            let vpc = b.section("AWS VPC (MSK Serverless)", 270.0, 40.0, 480.0, 350.0, amber);
            let msk = b.node("MSK Serverless", "Auto-Scaling + IAM Auth", 300.0, 180.0, 190.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsMsk), amber, Some(vpc));
            let lam = b.node("AWS Lambda", "Event Source Mapping", 545.0, 95.0, 175.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), amber, Some(vpc));
            let flink = b.node("Managed Flink", "Real-Time SQL / Java", 545.0, 235.0, 175.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, Some(vpc));
            let s3 = b.node("Amazon S3", "Iceberg Data Lake", 815.0, 180.0, 165.0, 84.0, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, None);

            b.edge(p1, msk, "IAM Auth", amber, pulse(1.2, 2, amber), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(msk, lam, "Trigger", amber, packets(1.3, 2, amber), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(msk, flink, "Stream", indigo, packets(1.2, 2, indigo), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(flink, s3, "Parquet", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(lam, s3, "Archive", emerald, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
        }
        ("aws-msk", "provisioned-zk") => {
            let p1 = b.node("Producers", "EC2 / EKS Services", 45.0, 195.0, 160.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsEc2), amber, None);
            let vpc = b.section("AWS VPC (MSK Provisioned - Legacy ZooKeeper)", 265.0, 40.0, 490.0, 370.0, amber);
            let zk = b.node("Managed ZooKeeper", "AWS-Managed Quorum", 295.0, 80.0, 185.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::ServerNode), slate, Some(vpc));
            let msk = b.node("MSK Brokers", "Multi-AZ Provisioned", 295.0, 205.0, 185.0, 90.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsMsk), amber, Some(vpc));
            let conn = b.node("MSK Connect", "Managed Kafka Connect", 535.0, 205.0, 185.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(vpc));
            let s3 = b.node("Amazon S3", "Data Lake Sink", 815.0, 195.0, 165.0, 84.0, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, None);

            b.edge(p1, msk, "Produce", amber, pulse(1.0, 2, amber), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(msk, zk, "Metadata", slate, ants(26.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(msk, conn, "Topics", amber, packets(1.2, 2, amber), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(conn, s3, "S3 Sink", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("aws-msk", _) => {
            // MSK Provisioned (KRaft 3.7+)
            let p1 = b.node("Producers", "EKS / EC2 / API GW", 45.0, 195.0, 160.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), amber, None);
            let vpc = b.section("AWS VPC (MSK Provisioned - KRaft 3.7+)", 265.0, 40.0, 495.0, 380.0, amber);
            let glue = b.node("Glue Schema Reg", "Avro / Protobuf", 295.0, 80.0, 185.0, 76.0, ShapeKind::RoundedRect, Some(SymbolIcon::AwsGlue), purple, Some(vpc));
            let msk = b.node("MSK KRaft Cluster", "Multi-AZ Brokers + Tiered", 295.0, 205.0, 185.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsMsk), amber, Some(vpc));
            let flink = b.node("Managed Flink", "Stateful Stream App", 540.0, 100.0, 185.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, Some(vpc));
            let conn = b.node("MSK Connect", "Sink Connectors", 540.0, 235.0, 185.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, Some(vpc));
            let s3 = b.node("Amazon S3", "Data Lake / Athena", 825.0, 175.0, 165.0, 84.0, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, None);

            b.edge(p1, msk, "Produce (TLS)", amber, pulse(1.1, 2, amber), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(msk, glue, "Schemas", purple, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(msk, flink, "Stream", indigo, packets(1.3, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(msk, conn, "Topics", amber, packets(1.1, 2, amber), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(flink, s3, "Curated", indigo, packets(1.2, 2, indigo), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(conn, s3, "Raw Sink", emerald, packets(1.0, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("azure-eventhubs-kafka", _) => {
            let p1 = b.node("Kafka Producers", "Standard Kafka Clients", 45.0, 180.0, 165.0, 84.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, None);
            let sec = b.section("Azure Event Hubs Namespace (Kafka API)", 270.0, 45.0, 440.0, 340.0, blue);
            let eh = b.node("Event Hubs", "Kafka Endpoint + Partitions", 305.0, 175.0, 190.0, 92.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureEventHubs), blue, Some(sec));
            let fn_node = b.node("Azure Functions", "Event-Driven Consumers", 535.0, 95.0, 155.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureFunctions), indigo, Some(sec));
            let lake = b.node("Data Lake Gen2", "Event Hubs Capture", 535.0, 235.0, 155.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::AzureDataLake), emerald, Some(sec));
            let db = b.node("Azure SQL / Cosmos", "Serving Layer", 770.0, 165.0, 165.0, 84.0, ShapeKind::Cylinder, Some(SymbolIcon::AzureCosmosDb), emerald, None);

            b.edge(p1, eh, "Kafka Protocol", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(eh, fn_node, "Consume", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(eh, lake, "Auto Capture", emerald, packets(1.0, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(fn_node, db, "Upsert", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("cloud-microservices", "sync-rest") => {
            let users = b.node("Web / Mobile", "Clients", 45.0, 180.0, 145.0, 80.0, ShapeKind::RoundedRect, Some(SymbolIcon::Users), blue, None);
            let gw = b.node("API Gateway", "Auth & Rate Limit", 245.0, 180.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), indigo, None);
            let sec = b.section("Kubernetes Cluster", 465.0, 50.0, 240.0, 330.0, blue);
            let s1 = b.node("Order Service", "REST / gRPC", 495.0, 100.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, Some(sec));
            let s2 = b.node("User Service", "REST / gRPC", 495.0, 240.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, Some(sec));
            let redis = b.node("Redis Cache", "Hot Reads", 770.0, 100.0, 155.0, 80.0, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, None);
            let db = b.node("PostgreSQL", "Primary DB", 770.0, 240.0, 155.0, 80.0, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, None);

            b.edge(users, gw, "HTTPS", blue, pulse(1.2, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(gw, s1, "/orders", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(gw, s2, "/users", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(s1, redis, "Cache", red, ants(26.0), NodeHitEffect::None, EdgeArrowStyle::TwoWay);
            b.edge(s1, db, "SQL", emerald, packets(1.0, 1, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(s2, db, "SQL", emerald, packets(1.0, 1, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("cloud-microservices", _) => {
            let users = b.node("Clients", "Web & Mobile", 40.0, 185.0, 145.0, 80.0, ShapeKind::RoundedRect, Some(SymbolIcon::Users), blue, None);
            let gw = b.node("API Gateway", "Load Balancer", 240.0, 185.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), indigo, None);
            b.set_flow_rule(gw, 1, 1, FlowDispatchMode::RoundRobin, 1.2);
            let sec = b.section("Microservices & Event Bus", 460.0, 45.0, 445.0, 350.0, indigo);
            let s1 = b.node("Order Service", "Producer", 490.0, 95.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, Some(sec));
            let s2 = b.node("Payment Service", "Producer", 490.0, 245.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, Some(sec));
            let kafka = b.node("Apache Kafka", "Event Backbone", 710.0, 170.0, 170.0, 90.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), purple, Some(sec));
            let db = b.node("PostgreSQL", "Read/Write Store", 960.0, 175.0, 160.0, 84.0, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, None);

            b.edge(users, gw, "HTTPS", blue, pulse(1.1, 3, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(gw, s1, "Route A", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(gw, s2, "Route B", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(s1, kafka, "OrderCreated", purple, packets(1.1, 2, purple), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(s2, kafka, "Paid", purple, packets(1.1, 2, purple), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(kafka, db, "Persist", emerald, packets(1.1, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
        ("ai-rag-pipeline", "azure-openai") => {
            let user = b.node("Enterprise User", "Web / Teams", 45.0, 175.0, 155.0, 82.0, ShapeKind::RoundedRect, Some(SymbolIcon::MsTeams), blue, None);
            let sec = b.section("Azure AI RAG Architecture", 260.0, 45.0, 470.0, 340.0, indigo);
            let orch = b.node("AI Orchestrator", "Prompt + Guardrails", 290.0, 175.0, 175.0, 86.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, Some(sec));
            let search = b.node("Azure AI Search", "Hybrid Vector Index", 520.0, 90.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureAiSearch), emerald, Some(sec));
            let llm = b.node("Azure OpenAI", "GPT-4o / Embeddings", 520.0, 235.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AzureOpenAi), purple, Some(sec));
            let blob = b.node("Azure Blob", "PDF / Docs Source", 790.0, 90.0, 160.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::AzureBlob), blue, None);

            b.edge(user, orch, "Question", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::TwoWay);
            b.edge(orch, search, "Retrieve Top-K", emerald, packets(1.2, 2, emerald), NodeHitEffect::RippleRing, EdgeArrowStyle::TwoWay);
            b.edge(orch, llm, "Grounded Prompt", purple, packets(1.2, 2, purple), NodeHitEffect::PulseGlow, EdgeArrowStyle::TwoWay);
            b.edge(blob, search, "Index Docs", blue, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
        }
        ("ai-rag-pipeline", _) => {
            let user = b.node("User App", "Chat / Copilot UI", 45.0, 175.0, 155.0, 82.0, ShapeKind::BrowserWindow, Some(SymbolIcon::Users), blue, None);
            let sec = b.section("AWS Bedrock RAG Pipeline", 260.0, 45.0, 470.0, 340.0, amber);
            let orch = b.node("Agent Orchestrator", "Lambda / ECS", 290.0, 175.0, 175.0, 86.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), amber, Some(sec));
            let kb = b.node("Vector Store", "OpenSearch / pgvector", 520.0, 90.0, 180.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, Some(sec));
            let llm = b.node("Amazon Bedrock", "Foundation Models", 520.0, 235.0, 180.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsBedrock), purple, Some(sec));
            let s3 = b.node("S3 Knowledge Base", "Documents", 790.0, 90.0, 160.0, 82.0, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, None);

            b.edge(user, orch, "Prompt", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::TwoWay);
            b.edge(orch, kb, "Semantic Search", emerald, packets(1.2, 2, emerald), NodeHitEffect::RippleRing, EdgeArrowStyle::TwoWay);
            b.edge(orch, llm, "Invoke Model", purple, packets(1.2, 2, purple), NodeHitEffect::PulseGlow, EdgeArrowStyle::TwoWay);
            b.edge(s3, kb, "Embed & Sync", emerald, ants(24.0), NodeHitEffect::None, EdgeArrowStyle::OneWay);
        }
        _ => {
            // CI/CD & GitOps
            let dev = b.node("Developer", "Git Push / PR", 40.0, 170.0, 145.0, 80.0, ShapeKind::RoundedRect, Some(SymbolIcon::User), blue, None);
            let git = b.node("GitHub Repo", "Main Branch", 235.0, 170.0, 155.0, 80.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::GitHub), slate, None);
            let ci = b.node("CI/CD Pipeline", "Build, Test & Scan", 440.0, 170.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::CiCd), indigo, None);
            let reg = b.node("Container Registry", "Signed Images", 655.0, 170.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Docker), blue, None);
            let k8s = b.node("Kubernetes", "GitOps Rollout", 870.0, 170.0, 165.0, 82.0, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), emerald, None);

            b.edge(dev, git, "PR Merge", blue, pulse(1.1, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(git, ci, "Trigger", indigo, packets(1.2, 2, indigo), NodeHitEffect::RippleRing, EdgeArrowStyle::OneWay);
            b.edge(ci, reg, "Push Image", blue, packets(1.2, 2, blue), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
            b.edge(reg, k8s, "Deploy", emerald, packets(1.2, 2, emerald), NodeHitEffect::PulseGlow, EdgeArrowStyle::OneWay);
        }
    }

    b.created_nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_templates_and_variants_instantiate_cleanly_with_distinct_kafka_designs() {
        for tpl in TEMPLATES {
            assert!(!tpl.variants.is_empty(), "template {} has no variants", tpl.id);
            for var in tpl.variants {
                let mut scene = SceneGraph::new();
                let created = instantiate_template(&mut scene, tpl.id, var.id, 100.0, 200.0);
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
                for edge in scene.edges() {
                    assert!(scene.nodes().iter().any(|n| n.id == edge.source_node));
                    assert!(scene.nodes().iter().any(|n| n.id == edge.target_node));
                }
            }
        }

        let mut kraft_scene = SceneGraph::new();
        instantiate_template(&mut kraft_scene, "apache-kafka", "kraft", 0.0, 0.0);
        let kraft_labels: Vec<&str> = kraft_scene.nodes().iter().map(|n| n.title.as_str()).collect();
        assert!(kraft_labels.iter().any(|l| l.contains("KRaft Controller")));
        assert!(!kraft_labels.iter().any(|l| l.contains("ZooKeeper Ensemble")));

        let mut zk_scene = SceneGraph::new();
        instantiate_template(&mut zk_scene, "apache-kafka", "zookeeper", 0.0, 0.0);
        let zk_labels: Vec<&str> = zk_scene.nodes().iter().map(|n| n.title.as_str()).collect();
        assert!(zk_labels.iter().any(|l| l.contains("ZooKeeper Ensemble")));
    }
}
