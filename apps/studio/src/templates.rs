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
        "k8s-production" => ("App Pods", "Control / DB", "Workers"),
        "observability-otel" => ("Collectors", "Storage Nodes", "Dashboards"),
        "redis-caching" => ("Redis Shards", "Sentinels / DB", "App Nodes"),
        "oauth-oidc-auth" => ("Auth Nodes", "Gateways", "API Services"),
        "pattern-cqrs" => ("Write Nodes", "Event/DB", "Read Nodes"),
        "pattern-saga" => ("Services", "Saga / Broker", "Workers"),
        "pattern-outbox-cdc" => ("App Nodes", "DB / Debezium", "Consumers"),
        "pattern-strangler" => ("Modern Svcs", "New DB", "Legacy Nodes"),
        "pattern-circuit-breaker" => ("API Gateways", "Core Services", "Fallbacks"),
        "backend-timeout-retry" => ("Gateways", "Services", "Downstreams"),
        "backend-rate-limiting" => ("Edge Proxies", "Limiters", "Workers"),
        "backend-bulkhead-isolation" => ("Pool A (Core)", "Pool B (Aux)", "Downstreams"),
        "backend-idempotency" => ("API Nodes", "Lock / Store", "Ledgers"),
        "backend-caching-patterns" => ("App Nodes", "Cache Nodes", "DB Replicas"),
        "db-sharding-partitioning" => ("Routers", "Shards", "Replicas"),
        "db-replication-ha" => ("Proxies", "Primaries", "Read Replicas"),
        "db-connection-pooling" => ("App Pods", "Poolers", "DB Nodes"),
        "db-schema-modeling" => ("Entities", "Core Tables", "Indexes / BI"),
        "lakehouse-medallion" => ("Spark Jobs", "Lake Tables", "BI / ML"),
        "modern-data-stack" => ("Connectors", "Warehouse", "BI Dashboards"),
        "multi-region-dr" => ("Region A Pods", "Global DB", "Region B Pods"),
        "aws-serverless" => ("Lambdas", "DynamoDB", "Workers"),
        "service-mesh" => ("Sidecar Pods", "Control Plane", "Gateways"),
        "graphql-federation" => ("Routers", "Subgraphs", "Databases"),
        "rabbitmq-amqp" => ("Broker Nodes", "Queues", "Workers"),
        "webhook-delivery" => ("API Nodes", "Queues", "Deliverers"),
        "db-sharding" => ("App Nodes", "DB Shards", "Replicas"),
        "deployment-strategy" => ("Blue/Stable", "LB / Ingress", "Green/Canary"),
        "net-vpc-subnets" => ("App Nodes", "NAT / TGW", "DB Subnets"),
        "sec-threat-web-owasp" => ("WAF Edges", "API Guards", "DB Roles"),
        "sec-ddos-bot-defense" => ("Scrub PoPs", "WAF / RL", "Origins"),
        "sec-lateral-movement" => ("Mesh Proxies", "Core Svcs", "SIEM / Alerts"),
        "sec-supply-chain-ci" => ("CI Runners", "Signers", "Cluster Gates"),
        "net-hybrid-vpn" => ("VPN Tunnels", "Routers", "Cloud Apps"),
        "net-dmz-waf" => ("WAF / Proxy", "Firewalls", "Core Apps"),
        "net-cdn-lb" => ("Edge PoPs", "Load Balancers", "Origins"),
        "sysdesign-high-scale" => ("WS / API Nodes", "Cache / PubSub", "Stores"),
        _ => ("CI Runners", "Registry", "K8s Pods"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateCategory {
    All,
    Streaming,
    Cloud,
    Network,
    Patterns,
    AiData,
    DevOps,
}

impl TemplateCategory {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Streaming => "Kafka & Streaming",
            Self::Cloud => "Cloud & Tech",
            Self::Network => "Network & Sec",
            Self::Patterns => "Design Patterns",
            Self::AiData => "AI & Data",
            Self::DevOps => "DevOps & Obs",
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
        icon: SymbolIcon::Confluent,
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
        icon: SymbolIcon::OpenShift,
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
    // --- De Facto Standard Technologies ---
    DiagramTemplate {
        id: "k8s-production",
        short_name: "Kubernetes",
        name: "Kubernetes Production Cluster",
        vendor: "CNCF / K8s",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::Kubernetes,
        accent_rgb: [50, 108, 229],
        summary: "Production Kubernetes workload routing with Gateway API or classic Ingress, Pods, and Stateful DB.",
        variants: &[
            TemplateVariant {
                id: "gateway-api",
                short_label: "Gateway API",
                label: "K8s 1.30+ (Gateway API + HTTPRoute)",
                architecture_note: "Modern Gateway API controller with HTTPRoute traffic splitting to Deployment Pods & StatefulSet.",
            },
            TemplateVariant {
                id: "ingress-nginx",
                short_label: "Ingress NGINX",
                label: "K8s Classic (Ingress + Service)",
                architecture_note: "Classic Ingress NGINX controller -> ClusterIP Services -> Deployment Pods + PVC Storage.",
            },
        ],
    },
    DiagramTemplate {
        id: "observability-otel",
        short_name: "Observability",
        name: "Observability (OTel / LGTM / ELK)",
        vendor: "CNCF / Grafana / Elastic",
        category: TemplateCategory::DevOps,
        icon: SymbolIcon::OpenTelemetry,
        accent_rgb: [234, 88, 12],
        summary: "Unified telemetry pipeline collecting metrics, logs, and distributed traces into dashboards.",
        variants: &[
            TemplateVariant {
                id: "otel-lgtm",
                short_label: "OTel + LGTM",
                label: "OpenTelemetry + Grafana LGTM",
                architecture_note: "OTel Collector fans out Metrics (Prometheus), Logs (Loki), and Traces (Tempo) to Grafana.",
            },
            TemplateVariant {
                id: "elk-stack",
                short_label: "Elastic ELK",
                label: "Elastic Stack (Beats + Logstash + ES)",
                architecture_note: "Filebeat/Metricbeat -> Logstash pipeline -> Elasticsearch Cluster -> Kibana.",
            },
        ],
    },
    DiagramTemplate {
        id: "redis-caching",
        short_name: "Redis HA",
        name: "Redis Caching & Session Tier",
        vendor: "Redis",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::Redis,
        accent_rgb: [220, 38, 38],
        summary: "Low-latency Cache-Aside / Read-Through tier protecting the primary database.",
        variants: &[
            TemplateVariant {
                id: "redis-cluster",
                short_label: "Cluster Shards",
                label: "Redis Cluster (Sharded Multi-Master)",
                architecture_note: "Hash-slot sharded Redis Cluster with automatic failover in front of Primary/Replica DB.",
            },
            TemplateVariant {
                id: "redis-sentinel",
                short_label: "Sentinel HA",
                label: "Redis Sentinel (HA Quorum)",
                architecture_note: "3-node Sentinel quorum monitoring Redis Primary & Replicas for automatic promotion.",
            },
        ],
    },
    DiagramTemplate {
        id: "oauth-oidc-auth",
        short_name: "OAuth2 / OIDC",
        name: "OAuth 2.1 / OIDC Zero-Trust Auth",
        vendor: "IETF / OIDC",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::Keycloak,
        accent_rgb: [15, 118, 110],
        summary: "Industry-standard identity federation with PKCE JWT validation or BFF cookie proxy.",
        variants: &[
            TemplateVariant {
                id: "oidc-pkce",
                short_label: "PKCE + JWT",
                label: "OAuth 2.1 + OIDC (PKCE + JWKS)",
                architecture_note: "Client authenticates via IdP (Keycloak/Auth0); API Gateway validates JWT against JWKS.",
            },
            TemplateVariant {
                id: "bff-pattern",
                short_label: "BFF Cookie",
                label: "BFF (Backend-for-Frontend Token Proxy)",
                architecture_note: "Browser uses HttpOnly session cookie; BFF holds OAuth tokens server-side & calls APIs.",
            },
        ],
    },
    // --- De Facto Architecture Design Patterns ---
    DiagramTemplate {
        id: "pattern-cqrs",
        short_name: "CQRS + ES",
        name: "CQRS & Event Sourcing",
        vendor: "Design Pattern",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Storage,
        accent_rgb: [79, 70, 229],
        summary: "Separate write (Command) and read (Query) models with optional append-only Event Store.",
        variants: &[
            TemplateVariant {
                id: "cqrs-es",
                short_label: "Event Sourcing",
                label: "CQRS + Event Store + Projector",
                architecture_note: "Commands append to Event Store -> Projector builds denormalized Read Views for Queries.",
            },
            TemplateVariant {
                id: "cqrs-simple",
                short_label: "Read/Write Split",
                label: "CQRS (Primary Write + Read Replica)",
                architecture_note: "Command Service writes to Primary DB; async replication feeds optimized Read Replicas.",
            },
        ],
    },
    DiagramTemplate {
        id: "pattern-saga",
        short_name: "Saga Pattern",
        name: "Saga (Distributed Transactions)",
        vendor: "Design Pattern",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Kafka,
        accent_rgb: [124, 58, 237],
        summary: "Coordinate multi-service transactions with compensating rollbacks instead of 2PC.",
        variants: &[
            TemplateVariant {
                id: "orchestration",
                short_label: "Orchestration",
                label: "Saga Orchestrator (Temporal / Step Fn)",
                architecture_note: "Central Orchestrator invokes Payment, Inventory, and Shipping with compensating rollbacks.",
            },
            TemplateVariant {
                id: "choreography",
                short_label: "Choreography",
                label: "Event-Driven Choreography",
                architecture_note: "Decentralized services react to domain events on Kafka/Broker and emit compensations.",
            },
        ],
    },
    DiagramTemplate {
        id: "pattern-outbox-cdc",
        short_name: "Outbox + CDC",
        name: "Transactional Outbox & CDC",
        vendor: "Design Pattern",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Debezium,
        accent_rgb: [16, 185, 129],
        summary: "Guarantee atomic DB write + event publish without dual-write inconsistencies.",
        variants: &[
            TemplateVariant {
                id: "debezium-cdc",
                short_label: "Debezium WAL",
                label: "Outbox Table + Debezium Log-Tailing CDC",
                architecture_note: "Single ACID tx writes domain + outbox table; Debezium tails DB WAL into Kafka.",
            },
            TemplateVariant {
                id: "polling-relay",
                short_label: "Polling Relay",
                label: "Outbox Table + Polling Relay Worker",
                architecture_note: "Background relay polls unpublished outbox rows and publishes to message broker.",
            },
        ],
    },
    DiagramTemplate {
        id: "pattern-strangler",
        short_name: "Strangler Fig",
        name: "Strangler Fig (Legacy Migration)",
        vendor: "Design Pattern",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::LoadBalancer,
        accent_rgb: [217, 119, 6],
        summary: "Incrementally migrate a legacy monolith to microservices behind a routing facade.",
        variants: &[
            TemplateVariant {
                id: "api-facade",
                short_label: "Routing Facade",
                label: "Strangler Facade (Modern + Legacy Split)",
                architecture_note: "Routing Facade sends migrated paths to New Services and remaining paths to Legacy Monolith.",
            },
        ],
    },
    DiagramTemplate {
        id: "pattern-circuit-breaker",
        short_name: "Circuit Breaker",
        name: "Edge Resilience (CB + Rate Limit + DLQ)",
        vendor: "Design Pattern",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Firewall,
        accent_rgb: [220, 38, 38],
        summary: "Protect downstream services from cascading failures with Rate Limiting, Circuit Breaker, and DLQ.",
        variants: &[
            TemplateVariant {
                id: "resilient-edge",
                short_label: "CB + RL + DLQ",
                label: "Rate Limiter -> Circuit Breaker -> Fallback/DLQ",
                architecture_note: "Trips circuit on failures to serve cached fallback or route failed messages to a DLQ.",
            },
        ],
    },
    DiagramTemplate {
        id: "backend-timeout-retry",
        short_name: "Timeout & Retry",
        name: "Timeout, Retry & Deadline Propagation",
        vendor: "Backend Concept",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Monitor,
        accent_rgb: [234, 88, 12],
        summary: "Prevent hung threads and retry storms using deadline budgets, exponential backoff + jitter, or hedged requests.",
        variants: &[
            TemplateVariant {
                id: "timeout-budget",
                short_label: "Deadline Budget",
                label: "Timeout Budget + Exponential Backoff & Jitter",
                architecture_note: "Propagates remaining deadline (2000ms -> 1500ms -> 500ms) across hops; retries with backoff+jitter or returns fast fallback.",
            },
            TemplateVariant {
                id: "hedged-requests",
                short_label: "Hedged Calls",
                label: "Hedged Requests (Tail Latency Mitigation)",
                architecture_note: "Fires a secondary replica request after p95 delay (80ms); first response wins and cancels the slower in-flight call.",
            },
        ],
    },
    DiagramTemplate {
        id: "backend-rate-limiting",
        short_name: "Rate Limiting",
        name: "Rate Limiting & Load Shedding",
        vendor: "Backend Concept",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Firewall,
        accent_rgb: [220, 38, 38],
        summary: "Absorb traffic spikes gracefully with distributed Token Buckets or AIMD adaptive concurrency load shedding.",
        variants: &[
            TemplateVariant {
                id: "token-bucket",
                short_label: "Token Bucket",
                label: "Distributed Token Bucket (Redis + 429 Shed)",
                architecture_note: "Checks per-tenant burst & refill quota in Redis; passes allowed traffic and sheds excess with HTTP 429 + Retry-After.",
            },
            TemplateVariant {
                id: "adaptive-concurrency",
                short_label: "Load Shedding",
                label: "Adaptive Concurrency & Priority Load Shedding",
                architecture_note: "Dynamically adjusts in-flight limit via latency gradient; prioritizes critical checkout over low-priority background calls.",
            },
        ],
    },
    DiagramTemplate {
        id: "backend-bulkhead-isolation",
        short_name: "Bulkhead",
        name: "Bulkhead & Blast-Radius Isolation",
        vendor: "Backend Concept",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::LoadBalancer,
        accent_rgb: [79, 70, 229],
        summary: "Isolate resource pools or tenant cells so one slow dependency cannot exhaust threads for the entire service.",
        variants: &[
            TemplateVariant {
                id: "thread-pool-bulkhead",
                short_label: "Pool Isolation",
                label: "Isolated Thread / Connection Pool Bulkheads",
                architecture_note: "Splits Payments (20 threads) and Recommendations (10 threads) so a slow Recs service never starves Payments.",
            },
            TemplateVariant {
                id: "cell-architecture",
                short_label: "Cell-Based",
                label: "Cell-Based Architecture (Tenant Blast Radius)",
                architecture_note: "Routes tenants via consistent hash to independent self-contained cells (App + Cache + DB) capping outage blast radius.",
            },
        ],
    },
    DiagramTemplate {
        id: "backend-idempotency",
        short_name: "Idempotency",
        name: "Idempotency & Distributed Locking",
        vendor: "Backend Concept",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Storage,
        accent_rgb: [16, 185, 129],
        summary: "Make network retries safe from duplicate writes or double charges using Idempotency Keys or Fencing Tokens.",
        variants: &[
            TemplateVariant {
                id: "idempotency-key",
                short_label: "Idempotency Key",
                label: "Idempotency-Key + Atomic Result Cache",
                architecture_note: "Client sends UUID Idempotency-Key on retries; server deduplicates via lock + stored result so payment executes exactly once.",
            },
            TemplateVariant {
                id: "distributed-lock",
                short_label: "Fencing Token",
                label: "Distributed Lock + Monotonic Fencing Token",
                architecture_note: "Lock service issues incrementing fencing tokens; storage rejects stale writes from GC-paused workers with older tokens.",
            },
        ],
    },
    DiagramTemplate {
        id: "backend-caching-patterns",
        short_name: "Cache Stampede",
        name: "Caching Patterns & Stampede Protection",
        vendor: "Backend Concept",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Redis,
        accent_rgb: [14, 165, 233],
        summary: "Prevent thundering-herd DB collapses on cache expiry with Singleflight coalescing or Write-Behind batching.",
        variants: &[
            TemplateVariant {
                id: "cache-aside-singleflight",
                short_label: "Singleflight",
                label: "Cache-Aside + Singleflight Coalescing",
                architecture_note: "Coalesces 1,000 concurrent misses for the same hot key into 1 DB query, repopulates Redis, and fans out the result.",
            },
            TemplateVariant {
                id: "write-through-behind",
                short_label: "Write-Behind",
                label: "Write-Through vs Async Write-Behind Queue",
                architecture_note: "Writes hit Redis immediately for sub-ms latency while a background queue batches durable flushes into the primary DB.",
            },
        ],
    },
    DiagramTemplate {
        id: "db-sharding-partitioning",
        short_name: "DB Sharding",
        name: "Database Sharding & Partitioning",
        vendor: "Database Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Storage,
        accent_rgb: [79, 70, 229],
        summary: "Scale write throughput and table sizes horizontally with consistent-hash sharding or time-range partitioning.",
        variants: &[
            TemplateVariant {
                id: "hash-sharding",
                short_label: "Hash Sharding",
                label: "Consistent-Hash Horizontal Sharding",
                architecture_note: "Shard router hashes tenant_id to route reads/writes across independent primary shards with linear write scaling.",
            },
            TemplateVariant {
                id: "time-partitioning",
                short_label: "Time Partitions",
                label: "Hot / Warm / Cold Time-Range Partitioning",
                architecture_note: "Keeps current month on fast NVMe partitions while aging older partitions to compressed archive storage.",
            },
        ],
    },
    DiagramTemplate {
        id: "db-replication-ha",
        short_name: "DB Replication",
        name: "Database Replication & Read/Write Split",
        vendor: "Database Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Storage,
        accent_rgb: [16, 185, 129],
        summary: "Scale read traffic and guarantee high availability with Primary-Replica WAL streaming or Active-Active sync.",
        variants: &[
            TemplateVariant {
                id: "primary-replicas",
                short_label: "Read/Write Split",
                label: "Primary + Async Read Replicas (WAL Streaming)",
                architecture_note: "Routes mutations to Primary DB and scales heavy SELECT queries horizontally across streaming Read Replicas.",
            },
            TemplateVariant {
                id: "multi-primary",
                short_label: "Multi-Primary",
                label: "Multi-Region Active-Active Replication",
                architecture_note: "Regional primaries accept local low-latency writes and synchronize bi-directionally with conflict resolution.",
            },
        ],
    },
    DiagramTemplate {
        id: "db-connection-pooling",
        short_name: "DB Pooling",
        name: "Connection Pooling & OLTP/OLAP Split",
        vendor: "Database Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::LoadBalancer,
        accent_rgb: [217, 119, 6],
        summary: "Prevent database connection exhaustion with PgBouncer transaction pooling or isolate heavy analytics via CDC.",
        variants: &[
            TemplateVariant {
                id: "pgbouncer-pool",
                short_label: "PgBouncer Pool",
                label: "Transaction Connection Pooling (PgBouncer)",
                architecture_note: "Multiplexes hundreds of stateless app pods onto a tight pool of 50 backend DB connections.",
            },
            TemplateVariant {
                id: "oltp-olap-split",
                short_label: "OLTP -> OLAP",
                label: "OLTP Row Store + CDC -> OLAP Columnar",
                architecture_note: "Offloads heavy analytical aggregations from transactional Postgres to columnar ClickHouse via Debezium CDC.",
            },
        ],
    },
    DiagramTemplate {
        id: "db-schema-modeling",
        short_name: "Schema & Indexes",
        name: "Database Schema, PK/FK & Indexes (ERD)",
        vendor: "Database Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Storage,
        accent_rgb: [14, 165, 233],
        summary: "Full SQL ER tables with PK, FK, UQ, B-Tree, Partial, and GIN JSONB indexes.",
        variants: &[
            TemplateVariant {
                id: "erd-3nf",
                short_label: "3NF OLTP ERD",
                label: "Normalized 3NF E-Commerce ERD (PK / FK / UQ / IDX)",
                architecture_note: "Full ER tables for users, orders, order_items, and products with PK, FK, UQ, and composite indexes.",
            },
            TemplateVariant {
                id: "indexing-btree-gin",
                short_label: "Indexes (B-Tree/GIN)",
                label: "Database Indexing Strategy (B-Tree, Covering, Partial, GIN)",
                architecture_note: "Shows primary key clustering, composite covering indexes, partial active-row indexes, and JSONB GIN indexes.",
            },
            TemplateVariant {
                id: "star-schema",
                short_label: "Star Schema",
                label: "Analytics Star Schema (Dimensions -> Fact)",
                architecture_note: "Surrounds a central fact_sales ER table with dim_customer and dim_product for ultra-fast BI joins.",
            },
        ],
    },
    // --- Data & Lakehouse ---
    DiagramTemplate {
        id: "lakehouse-medallion",
        short_name: "Medallion Lake",
        name: "Medallion Lakehouse (Bronze/Silver/Gold)",
        vendor: "Databricks / Iceberg",
        category: TemplateCategory::AiData,
        icon: SymbolIcon::ApacheSpark,
        accent_rgb: [217, 119, 6],
        summary: "Layered lakehouse architecture refining raw data through Bronze, Silver, and Gold tables.",
        variants: &[
            TemplateVariant {
                id: "delta-iceberg",
                short_label: "Batch Spark",
                label: "Spark + Delta / Iceberg (Bronze -> Silver -> Gold)",
                architecture_note: "Ingests raw data into Bronze, cleans into Silver, and aggregates Gold marts for BI & ML.",
            },
            TemplateVariant {
                id: "streaming-lakehouse",
                short_label: "Streaming Flink",
                label: "Kafka -> Flink -> Iceberg Lakehouse",
                architecture_note: "Real-time Kafka ingestion processed by Flink directly into Iceberg Silver & Gold tables.",
            },
        ],
    },
    DiagramTemplate {
        id: "modern-data-stack",
        short_name: "Modern Data",
        name: "Modern Data Stack (ELT + dbt + BI)",
        vendor: "Snowflake / dbt",
        category: TemplateCategory::AiData,
        icon: SymbolIcon::Snowflake,
        accent_rgb: [14, 165, 233],
        summary: "Cloud ELT pipeline with automated ingestion, dbt SQL transformations, and BI analytics.",
        variants: &[
            TemplateVariant {
                id: "dbt-warehouse",
                short_label: "ELT + dbt",
                label: "Fivetran/Airbyte -> Warehouse + dbt -> BI",
                architecture_note: "Zero-code connectors land raw tables; dbt transforms into governed models for BI dashboards.",
            },
            TemplateVariant {
                id: "airflow-etl",
                short_label: "Airflow DAGs",
                label: "Apache Airflow Orchestrated Warehouse",
                architecture_note: "Airflow schedules Python/SQL DAGs across Data Lake, Cloud Warehouse, and ML Feature Store.",
            },
        ],
    },
    // --- Cloud & High Availability ---
    DiagramTemplate {
        id: "multi-region-dr",
        short_name: "Multi-Region DR",
        name: "Multi-Region Active-Active / DR",
        vendor: "Multi-Cloud HA",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::Globe,
        accent_rgb: [37, 99, 235],
        summary: "Geo-distributed high availability with global routing and cross-region database replication.",
        variants: &[
            TemplateVariant {
                id: "active-active",
                short_label: "Active-Active",
                label: "Global DNS -> Dual Active Regions + Global DB",
                architecture_note: "Geo-routed traffic hits both Region A and Region B concurrently with global DB replication.",
            },
            TemplateVariant {
                id: "active-passive",
                short_label: "Warm Standby",
                label: "Primary Region + Warm Standby Failover",
                architecture_note: "Primary region serves 100% traffic while async replication keeps DR region ready for failover.",
            },
        ],
    },
    DiagramTemplate {
        id: "aws-serverless",
        short_name: "AWS Serverless",
        name: "AWS Serverless Event-Driven App",
        vendor: "AWS",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::AwsLambda,
        accent_rgb: [234, 88, 12],
        summary: "Zero-server AWS architecture with CloudFront, API Gateway, Lambda, SQS/EventBridge, and DynamoDB.",
        variants: &[
            TemplateVariant {
                id: "event-driven",
                short_label: "EventBridge/SQS",
                label: "API GW -> Lambda -> SQS/EventBridge -> DynamoDB",
                architecture_note: "Decoupled async Lambda workers triggered by EventBridge/SQS writing to DynamoDB.",
            },
            TemplateVariant {
                id: "rest-lambda",
                short_label: "Sync REST",
                label: "CloudFront -> API GW -> Lambda -> DynamoDB/S3",
                architecture_note: "Direct synchronous serverless API backed by DynamoDB and S3 static assets.",
            },
        ],
    },
    DiagramTemplate {
        id: "service-mesh",
        short_name: "Service Mesh",
        name: "Zero-Trust Service Mesh (Istio / Envoy)",
        vendor: "CNCF / Istio",
        category: TemplateCategory::Cloud,
        icon: SymbolIcon::Istio,
        accent_rgb: [79, 70, 229],
        summary: "Automatic mTLS encryption, traffic policies, and observability via Envoy sidecar proxies.",
        variants: &[
            TemplateVariant {
                id: "istio-mtls",
                short_label: "Istio mTLS",
                label: "Istio Control Plane + Envoy Sidecars",
                architecture_note: "Istiod distributes mTLS certs & routing rules; Envoy sidecars secure all east-west pod traffic.",
            },
        ],
    },
    // --- API & Messaging ---
    DiagramTemplate {
        id: "graphql-federation",
        short_name: "GraphQL Fed",
        name: "GraphQL Federation (Supergraph)",
        vendor: "Apollo / GraphQL",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::GraphQl,
        accent_rgb: [192, 38, 211],
        summary: "Unified Supergraph Router composing distributed domain Subgraph microservices.",
        variants: &[
            TemplateVariant {
                id: "supergraph",
                short_label: "Supergraph",
                label: "Apollo Router -> Domain Subgraphs",
                architecture_note: "Clients send one GraphQL query; Router plans & fans out across Users, Orders, and Products subgraphs.",
            },
        ],
    },
    DiagramTemplate {
        id: "rabbitmq-amqp",
        short_name: "RabbitMQ",
        name: "RabbitMQ / AMQP Exchange Patterns",
        vendor: "RabbitMQ",
        category: TemplateCategory::Streaming,
        icon: SymbolIcon::RabbitMq,
        accent_rgb: [234, 88, 12],
        summary: "Flexible AMQP message routing with Topic/Fanout exchanges, worker queues, and Dead-Letter Queue.",
        variants: &[
            TemplateVariant {
                id: "topic-dlq",
                short_label: "Topic + DLQ",
                label: "Topic Exchange -> Bound Queues + DLQ",
                architecture_note: "Routing keys direct messages to specialized queues with automatic Dead-Letter Queue on retries.",
            },
            TemplateVariant {
                id: "fanout-pubsub",
                short_label: "Fanout PubSub",
                label: "Fanout Exchange -> Broadcast Queues",
                architecture_note: "Broadcasts every published message simultaneously to all bound subscriber queues.",
            },
        ],
    },
    DiagramTemplate {
        id: "webhook-delivery",
        short_name: "Webhooks",
        name: "Webhook Delivery & Retry Pipeline",
        vendor: "System Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Webhook,
        accent_rgb: [15, 118, 110],
        summary: "Reliable outbound HMAC-signed webhook delivery with queue buffering, backoff retries, and DLQ.",
        variants: &[
            TemplateVariant {
                id: "retry-dlq",
                short_label: "Backoff + DLQ",
                label: "Event API -> Queue -> Delivery Workers -> DLQ",
                architecture_note: "Signs payloads with HMAC, delivers asynchronously, retries with backoff, and isolates failures in DLQ.",
            },
        ],
    },
    // --- Databases & Deployment ---
    DiagramTemplate {
        id: "db-sharding",
        short_name: "DB Sharding",
        name: "Database Sharding & Read Replicas",
        vendor: "System Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Postgres,
        accent_rgb: [5, 150, 105],
        summary: "Horizontal database scaling via shard routing or read-replica load distribution.",
        variants: &[
            TemplateVariant {
                id: "hash-shards",
                short_label: "Hash Shards",
                label: "Shard Router -> Horizontal DB Shards",
                architecture_note: "Consistent-hash shard router distributes writes/reads evenly across independent DB shards.",
            },
            TemplateVariant {
                id: "read-replicas",
                short_label: "Read Replicas",
                label: "Primary Write DB -> Multi Read Replicas",
                architecture_note: "Writes hit Primary DB; async replication scales read-heavy workloads across replicas.",
            },
        ],
    },
    DiagramTemplate {
        id: "deployment-strategy",
        short_name: "Blue-Green",
        name: "Blue-Green & Canary Deployment",
        vendor: "DevOps Pattern",
        category: TemplateCategory::DevOps,
        icon: SymbolIcon::LoadBalancer,
        accent_rgb: [37, 99, 235],
        summary: "Zero-downtime progressive release patterns with instant traffic cutover and rollback.",
        variants: &[
            TemplateVariant {
                id: "blue-green",
                short_label: "Blue-Green",
                label: "Load Balancer -> Blue (Live) / Green (Stage)",
                architecture_note: "Instant 100% traffic switch from Blue to validated Green environment with 1-click rollback.",
            },
            TemplateVariant {
                id: "canary-rollout",
                short_label: "Canary 90/10",
                label: "Progressive Canary (90% Stable / 10% New)",
                architecture_note: "Shifts 10% live traffic to Canary while monitoring error rates before full promotion.",
            },
        ],
    },
    // --- Network & Security Architectures ---
    DiagramTemplate {
        id: "net-vpc-subnets",
        short_name: "VPC & Subnets",
        name: "Enterprise VPC & Subnet Topology",
        vendor: "Network / Cloud",
        category: TemplateCategory::Network,
        icon: SymbolIcon::AwsVpc,
        accent_rgb: [37, 99, 235],
        summary: "Segmented cloud network with Public DMZ, Private App, and Isolated Data subnets or Hub-Spoke TGW.",
        variants: &[
            TemplateVariant {
                id: "aws-3tier-vpc",
                short_label: "3-Tier VPC",
                label: "IGW -> Public (ALB/NAT) -> Private App -> Isolated DB",
                architecture_note: "Strict subnet isolation: only ALB/NAT sit in Public Subnet; Apps & DBs stay private.",
            },
            TemplateVariant {
                id: "hub-spoke-tgw",
                short_label: "Hub & Spoke",
                label: "Transit Gateway Hub -> Prod / Shared / DMZ Spokes",
                architecture_note: "Central Transit Gateway inspects & routes east-west traffic between isolated Spoke VPCs.",
            },
        ],
    },
    DiagramTemplate {
        id: "net-hybrid-vpn",
        short_name: "Hybrid VPN",
        name: "Hybrid Cloud VPN & Direct Connect",
        vendor: "Enterprise Network",
        category: TemplateCategory::Network,
        icon: SymbolIcon::Vpn,
        accent_rgb: [79, 70, 229],
        summary: "Secure private connectivity linking on-prem data centers or remote users to cloud VPCs.",
        variants: &[
            TemplateVariant {
                id: "direct-connect",
                short_label: "DX + VPN HA",
                label: "On-Prem DC -> Direct Connect + IPSec VPN Backup -> VPC",
                architecture_note: "Dedicated private fiber (Direct Connect) with automatic BGP failover over IPSec VPN.",
            },
            TemplateVariant {
                id: "zero-trust-ztna",
                short_label: "Zero-Trust ZTNA",
                label: "Remote Users -> ZTNA Broker -> Private Connectors",
                architecture_note: "Identity-aware per-app Zero-Trust tunnels replacing legacy full-network VPNs.",
            },
        ],
    },
    DiagramTemplate {
        id: "net-dmz-waf",
        short_name: "DMZ & WAF",
        name: "DMZ, WAF & Edge Security Zone",
        vendor: "Network Security",
        category: TemplateCategory::Network,
        icon: SymbolIcon::Firewall,
        accent_rgb: [220, 38, 38],
        summary: "Defense-in-depth perimeter with DDoS/WAF, DMZ reverse proxy, internal firewall, and core zone.",
        variants: &[
            TemplateVariant {
                id: "edge-waf-dmz",
                short_label: "Perimeter DMZ",
                label: "Edge WAF -> DMZ Proxy -> Internal FW -> Core Zone",
                architecture_note: "Dual-firewall DMZ terminates TLS & inspects HTTP before allowing traffic into the Core LAN.",
            },
        ],
    },
    DiagramTemplate {
        id: "net-cdn-lb",
        short_name: "CDN & DNS LB",
        name: "Global CDN, DNS & L7 Load Balancing",
        vendor: "Edge Network",
        category: TemplateCategory::Network,
        icon: SymbolIcon::Cdn,
        accent_rgb: [14, 165, 233],
        summary: "Low-latency global delivery combining Anycast DNS, Edge CDN caching, and L7 origin load balancing.",
        variants: &[
            TemplateVariant {
                id: "global-anycast",
                short_label: "Anycast + L7",
                label: "Anycast DNS -> Edge CDN -> L7 LB -> Origin Pool",
                architecture_note: "Serves static/cached content from nearest Edge PoP and load-balances dynamic traffic to origins.",
            },
        ],
    },
    // --- Cybersecurity Threat Modeling & Defense Patterns ---
    DiagramTemplate {
        id: "sec-threat-web-owasp",
        short_name: "OWASP Defense",
        name: "Web Threat Model (SQLi / XSS / CSRF / SSRF)",
        vendor: "Security / Threat Model",
        category: TemplateCategory::Network,
        icon: SymbolIcon::Firewall,
        accent_rgb: [220, 38, 38],
        summary: "Defensive threat-modeling diagram showing how WAF, CSP, parameterized SQL, and egress firewalls block OWASP attacks.",
        variants: &[
            TemplateVariant {
                id: "owasp-sqli-xss-csrf",
                short_label: "SQLi / XSS / CSRF",
                label: "SQLi, XSS & CSRF Defense-in-Depth",
                architecture_note: "Blocks malicious payloads across Edge WAF + CSP, Origin/CSRF guard, prepared SQL statements, and least-privilege DB roles.",
            },
            TemplateVariant {
                id: "ssrf-imds-defense",
                short_label: "SSRF & IMDSv2",
                label: "SSRF Prevention & Cloud Metadata Isolation",
                architecture_note: "Validates outbound URLs via allowlist + egress proxy blocking RFC1918 / 169.254.169.254 and enforces IMDSv2 hop-limit=1.",
            },
        ],
    },
    DiagramTemplate {
        id: "sec-ddos-bot-defense",
        short_name: "DDoS & Bots",
        name: "DDoS Scrubbing & Credential Stuffing Defense",
        vendor: "Security / Threat Model",
        category: TemplateCategory::Network,
        icon: SymbolIcon::Firewall,
        accent_rgb: [234, 88, 12],
        summary: "Absorb L3/L4/L7 volumetric DDoS floods and block automated credential stuffing before reaching origin servers.",
        variants: &[
            TemplateVariant {
                id: "ddos-l3-l7",
                short_label: "L3/L4/L7 DDoS",
                label: "Anycast Scrubbing -> L7 WAF -> Origin Shield",
                architecture_note: "Drops volumetric SYN/UDP floods at Anycast PoPs, rate-limits L7 spikes at WAF, and shields origin capacity.",
            },
            TemplateVariant {
                id: "credential-stuffing",
                short_label: "Cred Stuffing",
                label: "Credential Stuffing & Account Takeover Guard",
                architecture_note: "Detects login velocity anomalies, enforces MFA step-up challenge, and alerts SIEM on brute-force waves.",
            },
        ],
    },
    DiagramTemplate {
        id: "sec-lateral-movement",
        short_name: "Lateral Containment",
        name: "Zero-Trust & Lateral Movement Containment",
        vendor: "Security / Threat Model",
        category: TemplateCategory::Network,
        icon: SymbolIcon::LoadBalancer,
        accent_rgb: [124, 58, 237],
        summary: "Contain a compromised edge workload using SPIFFE mTLS micro-segmentation, short-lived IAM tokens, and runtime SIEM.",
        variants: &[
            TemplateVariant {
                id: "mtls-segmentation",
                short_label: "mTLS Segment",
                label: "Compromised Edge Pod -> mTLS Deny-by-Default",
                architecture_note: "NetworkPolicy + mTLS service mesh blocks east-west pivoting while Falco streams runtime anomalies to SIEM.",
            },
            TemplateVariant {
                id: "short-lived-iam",
                short_label: "Ephemeral IAM",
                label: "Short-Lived OIDC Tokens & Dynamic DB Secrets",
                architecture_note: "Eliminates static credentials with 15-min OIDC tokens, dynamic Vault DB leases, and automated key revocation.",
            },
        ],
    },
    DiagramTemplate {
        id: "sec-supply-chain-ci",
        short_name: "Supply Chain (SLSA)",
        name: "CI/CD Supply Chain Security (SLSA & Cosign)",
        vendor: "Security / Threat Model",
        category: TemplateCategory::Network,
        icon: SymbolIcon::Monitor,
        accent_rgb: [16, 185, 129],
        summary: "Prevent dependency tampering and unauthorized image deploys with signed commits, SBOM/SAST, Cosign, and admission gates.",
        variants: &[
            TemplateVariant {
                id: "slsa-cosign",
                short_label: "SLSA + Cosign",
                label: "Signed Git -> Ephemeral CI + SBOM -> Admission Gate",
                architecture_note: "Builds in isolated ephemeral runners, signs container digests with Cosign, and blocks unsigned images in Kubernetes.",
            },
        ],
    },
    // --- Classic High-Scale System Design ---
    DiagramTemplate {
        id: "sysdesign-high-scale",
        short_name: "System Design",
        name: "High-Scale System Design (Chat / Feed)",
        vendor: "System Design",
        category: TemplateCategory::Patterns,
        icon: SymbolIcon::Users,
        accent_rgb: [124, 58, 237],
        summary: "Classic distributed system designs for real-time WebSocket chat and fan-out social feeds.",
        variants: &[
            TemplateVariant {
                id: "realtime-chat",
                short_label: "Realtime Chat",
                label: "WebSocket Gateway -> Redis PubSub -> Message DB",
                architecture_note: "Stateful WebSocket gateways coordinate cross-server messaging via Redis PubSub & durable store.",
            },
            TemplateVariant {
                id: "social-feed",
                short_label: "Social Feed",
                label: "Fanout-on-Write -> Feed Cache + Social Graph DB",
                architecture_note: "New posts fan out asynchronously into followers' precomputed Redis timeline caches.",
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
            let p2 = b.node("CDC Source", "Debezium / DB", C1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Debezium), blue, s1);

            let s2 = b.section("2. Apache Kafka 2.x/3.x (ZooKeeper)", X2, TOP_Y, W1, H3, indigo);
            let zk = b.node("ZooKeeper Ensemble", "Metadata Quorum", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ZooKeeper), amber, s2);
            let brokers = b.node("Kafka Brokers", "Partitions & Replicas", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), indigo, s2);
            let sr = b.node("Schema Registry", "Avro / Protobuf", C2A, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Storage), purple, s2);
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
            let kraft = b.node("KRaft Controllers", "Raft Metadata Quorum", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Lock), emerald, s2);
            let brokers = b.node("Kafka Brokers", "KRaft Partition Leaders", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), indigo, s2);
            let sr = b.node("Schema Registry", "Avro / JSON Schema", C2A, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Storage), purple, s2);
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
            let cc = b.node("Control Center", "Monitoring & Ops", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), purple, s2);
            let brokers = b.node("Confluent Server", "KRaft + Tiered Storage", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Confluent), blue, s2);
            let sr = b.node("Schema Registry", "Data Contracts", C2A, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Lock), purple, s2);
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
            let sr = b.node("Stream Governance", "Schema + Data Catalog", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Lock), purple, s2);
            let kora = b.node("Kora Cluster", "Elastic Compute + S3", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Confluent), blue, s2);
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
            let op = b.node("Cluster Operator", "Strimzi Reconciler", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::OpenShift), red, s2);
            let zk = b.node("ZooKeeper Pods", "StatefulSet Quorum", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ZooKeeper), amber, s2);
            let brokers = b.node("Kafka Brokers", "StatefulSet + PVC", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), red, s2);
            let ent = b.node("Entity Operator", "Topic & User Ops", C2B, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), slate, s2);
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
            let op = b.node("Strimzi Operator", "KafkaNodePool CRDs", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::OpenShift), red, s2);
            let brokers = b.node("KRaft NodePools", "Controller + Brokers", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), red, s2);
            let cc = b.node("Cruise Control", "Auto Rebalance", C2A, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), purple, s2);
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
            let zk = b.node("Managed ZooKeeper", "AWS Quorum Nodes", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ZooKeeper), slate, s2);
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
            let glue = b.node("Glue Schema Reg", "Avro / Protobuf", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsGlue), purple, s2);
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
            let users = b.node("Web / Mobile", "Clients", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Users), blue, s1);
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
            let users = b.node("Clients", "Web & Mobile", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Users), blue, s1);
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
            let user = b.node("Enterprise User", "Web / Teams", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::MsTeams), blue, s1);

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
        // --- De Facto Standard Technologies ---
        ("k8s-production", "ingress-nginx") => {
            let s1 = b.section("1. Edge Traffic", X1, TOP_Y, W1, H2, blue);
            let users = b.node("External Clients", "HTTPS / DNS", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, s1);

            let s2 = b.section("2. Kubernetes Cluster (Ingress)", X2, TOP_Y, W2, H2, indigo);
            let ing = b.node("Ingress NGINX", "TLS + Path Rules", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Nginx), indigo, s2);
            let svc_a = b.node("Web Deployment", "ClusterIP + Pods", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), blue, s2);
            let svc_b = b.node("API Deployment", "ClusterIP + HPA", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), blue, s2);
            b.set_instances(svc_a, pri);
            b.set_instances(svc_b, wrk);

            let s3 = b.section("3. Stateful Storage", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("StatefulSet DB", "Primary + PVC", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(db, ctl);

            b.edge(users, ing, "HTTPS", blue, EdgeArrowStyle::OneWay);
            b.edge(ing, svc_a, "/*", indigo, EdgeArrowStyle::OneWay);
            b.edge(ing, svc_b, "/api/*", indigo, EdgeArrowStyle::OneWay);
            b.edge(svc_b, db, "SQL", emerald, EdgeArrowStyle::OneWay);
        }
        ("k8s-production", _) => {
            let s1 = b.section("1. Edge Traffic", X1, TOP_Y, W1, H2, blue);
            let users = b.node("External Clients", "HTTPS / gRPC", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, s1);

            let s2 = b.section("2. Kubernetes 1.30+ (Gateway API)", X2, TOP_Y, W2, H2, indigo);
            let gw = b.node("Gateway Controller", "HTTPRoute / Canary", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), indigo, s2);
            let pods_a = b.node("App Pods v1", "90% Traffic + HPA", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), blue, s2);
            let pods_b = b.node("App Pods v2", "10% Canary", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), emerald, s2);
            b.set_instances(pods_a, pri);
            b.set_instances(pods_b, wrk);

            let s3 = b.section("3. Data & Config", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("Managed Postgres", "Stateful Data", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(db, ctl);

            b.edge(users, gw, "HTTPS", blue, EdgeArrowStyle::OneWay);
            b.edge(gw, pods_a, "90% Route", indigo, EdgeArrowStyle::OneWay);
            b.edge(gw, pods_b, "10% Canary", emerald, EdgeArrowStyle::OneWay);
            b.edge(pods_a, db, "SQL", emerald, EdgeArrowStyle::OneWay);
            b.edge(pods_b, db, "SQL", emerald, EdgeArrowStyle::OneWay);
        }
        ("observability-otel", "elk-stack") => {
            let s1 = b.section("1. Shippers", X1, TOP_Y, W1, H2, blue);
            let apps = b.node("App Hosts", "Filebeat / Metricbeat", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. Elastic Pipeline", X2, TOP_Y, W2, H2, amber);
            let ls = b.node("Logstash", "Parse & Enrich", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Logstash), amber, s2);
            let es = b.node("Elasticsearch", "Inverted Index", C2B, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Elasticsearch), indigo, s2);
            b.set_instances(ls, pri);
            b.set_instances(es, ctl);

            let s3 = b.section("3. Visualization", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let kib = b.node("Kibana", "Logs & Alerts", C3_W2, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kibana), emerald, s3);
            b.set_instances(kib, wrk);

            b.edge(apps, ls, "Beats", blue, EdgeArrowStyle::OneWay);
            b.edge(ls, es, "Bulk Index", amber, EdgeArrowStyle::OneWay);
            b.edge(es, kib, "Query", emerald, EdgeArrowStyle::TwoWay);
        }
        ("observability-otel", _) => {
            let s1 = b.section("1. Instrumented Apps", X1, TOP_Y, W1, H3, blue);
            let apps = b.node("Services (OTel SDK)", "Metrics/Logs/Traces", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. OpenTelemetry + LGTM Storage", X2, TOP_Y, W2, H3, amber);
            let col = b.node("OTel Collector", "OTLP Receiver/Batch", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::OpenTelemetry), amber, s2);
            let prom = b.node("Prometheus / Mimir", "Metrics TSDB", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Prometheus), red, s2);
            let loki = b.node("Grafana Loki", "Log Aggregation", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), indigo, s2);
            let tempo = b.node("Grafana Tempo", "Distributed Traces", C2B, R2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), purple, s2);
            b.set_instances(col, pri);
            b.set_instances(prom, ctl);

            let s3 = b.section("3. Dashboards & Alerts", X3_AFTER_W2, TOP_Y, W1, H3, emerald);
            let graf = b.node("Grafana", "Unified SLO Views", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Grafana), amber, s3);
            b.set_instances(graf, wrk);

            b.edge(apps, col, "OTLP gRPC", blue, EdgeArrowStyle::OneWay);
            b.edge(col, prom, "Metrics", red, EdgeArrowStyle::OneWay);
            b.edge(col, loki, "Logs", indigo, EdgeArrowStyle::OneWay);
            b.edge(col, tempo, "Traces", purple, EdgeArrowStyle::OneWay);
            b.edge(prom, graf, "PromQL", red, EdgeArrowStyle::OneWay);
            b.edge(loki, graf, "LogQL", indigo, EdgeArrowStyle::OneWay);
            b.edge(tempo, graf, "TraceQL", purple, EdgeArrowStyle::OneWay);
        }
        ("redis-caching", "redis-sentinel") => {
            let s1 = b.section("1. Application Tier", X1, TOP_Y, W1, H2, blue);
            let app = b.node("App Services", "Cache-Aside Client", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(app, wrk);

            let s2 = b.section("2. Redis Sentinel HA", X2, TOP_Y, W2, H2, red);
            let sent = b.node("Redis Sentinel", "Failover Quorum", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), amber, s2);
            let r_pri = b.node("Redis Primary", "Read / Write", C2A, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            let r_rep = b.node("Redis Replicas", "Async Replication", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            b.set_instances(sent, ctl);
            b.set_instances(r_rep, pri);

            let s3 = b.section("3. System of Record", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("PostgreSQL", "Primary DB", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);

            b.edge(app, r_pri, "GET / SET", red, EdgeArrowStyle::TwoWay);
            b.edge(sent, r_pri, "Monitor", amber, EdgeArrowStyle::TwoWay);
            b.edge(r_pri, r_rep, "Replicate", red, EdgeArrowStyle::OneWay);
            b.edge(r_rep, db, "Cache Miss", emerald, EdgeArrowStyle::OneWay);
        }
        ("redis-caching", _) => {
            let s1 = b.section("1. Application Tier", X1, TOP_Y, W1, H2, blue);
            let app = b.node("App Services", "Cache-Aside Client", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(app, wrk);

            let s2 = b.section("2. Redis Cluster (Sharded)", X2, TOP_Y, W1, H2, red);
            let r_cl = b.node("Redis Shards", "16384 Hash Slots", C2A, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            let db = b.node("PostgreSQL", "Primary + Replicas", C2A, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s2);
            b.set_instances(r_cl, pri);
            b.set_instances(db, ctl);

            let s3 = b.section("3. Persistence & Backup", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let snap = b.node("Object Storage", "RDB / AOF Backups", C3_W1, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);

            b.edge(app, r_cl, "Hit (<1ms)", red, EdgeArrowStyle::TwoWay);
            b.edge(app, db, "Miss Fallback", emerald, EdgeArrowStyle::TwoWay);
            b.edge(r_cl, snap, "RDB Snapshot", slate, EdgeArrowStyle::OneWay);
            b.edge(db, snap, "WAL Backup", emerald, EdgeArrowStyle::OneWay);
        }
        ("oauth-oidc-auth", "bff-pattern") => {
            let s1 = b.section("1. Browser Client", X1, TOP_Y, W1, H2, blue);
            let spa = b.node("Web SPA", "HttpOnly Cookie", C1, RM2, NW, NH, ShapeKind::BrowserWindow, Some(SymbolIcon::Browser), blue, s1);

            let s2 = b.section("2. BFF & Identity Provider", X2, TOP_Y, W2, H2, indigo);
            let bff = b.node("BFF Auth Proxy", "Session + Token Vault", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Lock), indigo, s2);
            let idp = b.node("OIDC IdP", "Keycloak / Auth0", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Keycloak), amber, s2);
            let redis = b.node("Session Store", "Encrypted Tokens", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            b.set_instances(bff, ctl);
            b.set_instances(idp, pri);

            let s3 = b.section("3. Internal APIs", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let api = b.node("Resource APIs", "Bearer JWT", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(api, wrk);

            b.edge(spa, bff, "Cookie HTTPS", blue, EdgeArrowStyle::TwoWay);
            b.edge(bff, idp, "OAuth Code", amber, EdgeArrowStyle::TwoWay);
            b.edge(bff, redis, "Session", red, EdgeArrowStyle::TwoWay);
            b.edge(idp, api, "JWKS Keys", slate, EdgeArrowStyle::OneWay);
        }
        ("oauth-oidc-auth", _) => {
            let s1 = b.section("1. Client App", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Web / Mobile App", "OAuth 2.1 + PKCE", C1, RM2, NW, NH, ShapeKind::MobileScreen, Some(SymbolIcon::MobileApp), blue, s1);

            let s2 = b.section("2. Identity & Edge Gateway", X2, TOP_Y, W1, H2, indigo);
            let idp = b.node("Auth Server (IdP)", "OIDC + JWT Issuer", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Keycloak), amber, s2);
            let gw = b.node("API Gateway", "JWT + JWKS Verify", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Lock), indigo, s2);
            b.set_instances(idp, pri);
            b.set_instances(gw, ctl);

            let s3 = b.section("3. Protected Resources", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let api = b.node("Microservices", "Scoped Claims", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(api, wrk);

            b.edge(cli, idp, "Login + PKCE", amber, EdgeArrowStyle::TwoWay);
            b.edge(cli, gw, "Bearer JWT", blue, EdgeArrowStyle::OneWay);
            b.edge(idp, gw, "JWKS PubKey", slate, EdgeArrowStyle::OneWay);
            b.edge(gw, api, "Verified Req", emerald, EdgeArrowStyle::OneWay);
        }
        // --- De Facto Architecture Design Patterns ---
        ("pattern-cqrs", "cqrs-simple") => {
            let s1 = b.section("1. API Entry", X1, TOP_Y, W1, H2, blue);
            let cmd_api = b.node("Command API", "POST / PUT / DEL", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Api), indigo, s1);
            let qry_api = b.node("Query API", "GET (Fast Reads)", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Api), emerald, s1);

            let s2 = b.section("2. Command & Query Services", X2, TOP_Y, W1, H2, indigo);
            let wr_svc = b.node("Write Service", "Domain Validation", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s2);
            let rd_svc = b.node("Read Service", "Denormalized DTOs", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            b.set_instances(wr_svc, pri);
            b.set_instances(rd_svc, wrk);

            let s3 = b.section("3. Split Data Stores", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let wr_db = b.node("Primary Write DB", "Normalized ACID", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), indigo, s3);
            let rd_db = b.node("Read Replicas", "Indexed Views", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(rd_db, ctl);

            b.edge(cmd_api, wr_svc, "Command", indigo, EdgeArrowStyle::OneWay);
            b.edge(qry_api, rd_svc, "Query", emerald, EdgeArrowStyle::OneWay);
            b.edge(wr_svc, wr_db, "Write", indigo, EdgeArrowStyle::OneWay);
            b.edge(wr_db, rd_db, "Async Sync", purple, EdgeArrowStyle::OneWay);
            b.edge(rd_svc, rd_db, "Read", emerald, EdgeArrowStyle::TwoWay);
        }
        ("pattern-cqrs", _) => {
            let s1 = b.section("1. Write & Read APIs", X1, TOP_Y, W1, H2, blue);
            let cmd = b.node("Command Handler", "Validate & Emit", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s1);
            let qry = b.node("Query Service", "Fast Read API", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s1);
            b.set_instances(cmd, pri);
            b.set_instances(qry, wrk);

            let s2 = b.section("2. Event Store & Read Store", X2, TOP_Y, W1, H2, purple);
            let es = b.node("Event Store", "Append-Only Log", C2A, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), purple, s2);
            let rd_db = b.node("Read View DB", "Materialized Views", C2A, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s2);
            b.set_instances(es, ctl);

            let s3 = b.section("3. Async Projection", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let proj = b.node("Event Projector", "Build Read Models", C3_W1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), purple, s3);
            b.set_instances(proj, wrk);

            b.edge(cmd, es, "Append Event", indigo, EdgeArrowStyle::OneWay);
            b.edge(es, proj, "Publish", purple, EdgeArrowStyle::OneWay);
            b.edge(proj, rd_db, "Update View", emerald, EdgeArrowStyle::OneWay);
            b.edge(qry, rd_db, "Query View", emerald, EdgeArrowStyle::TwoWay);
        }
        ("pattern-saga", "choreography") => {
            let s1 = b.section("1. Initiator", X1, TOP_Y, W1, H2, blue);
            let ord = b.node("Order Service", "Create Pending Order", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(ord, pri);

            let s2 = b.section("2. Event Backbone", X2, TOP_Y, W1, H2, purple);
            let bus = b.node("Event Bus (Kafka)", "Domain + Compensate", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), purple, s2);
            b.set_instances(bus, ctl);

            let s3 = b.section("3. Participating Services", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let pay = b.node("Payment Service", "Charge / Refund", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let inv = b.node("Inventory Service", "Reserve / Release", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), amber, s3);
            b.set_instances(pay, wrk);
            b.set_instances(inv, wrk);

            b.edge(ord, bus, "OrderCreated", blue, EdgeArrowStyle::TwoWay);
            b.edge(bus, pay, "Pay / Refund", emerald, EdgeArrowStyle::TwoWay);
            b.edge(bus, inv, "Reserve / Undo", amber, EdgeArrowStyle::TwoWay);
        }
        ("pattern-saga", _) => {
            let s1 = b.section("1. Entry Service", X1, TOP_Y, W1, H3, blue);
            let ord = b.node("Order API", "Start Checkout Saga", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Api), blue, s1);

            let s2 = b.section("2. Saga Coordinator", X2, TOP_Y, W1, H3, purple);
            let orch = b.node("Saga Orchestrator", "Temporal / Step Fn", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), purple, s2);
            b.set_instances(orch, ctl);

            let s3 = b.section("3. Step & Compensate Workers", X3_AFTER_W1, TOP_Y, W1, H3, emerald);
            let pay = b.node("1. Payment", "Charge / Refund", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let inv = b.node("2. Inventory", "Reserve / Release", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), amber, s3);
            let shp = b.node("3. Shipping", "Dispatch / Cancel", C3_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s3);
            b.set_instances(pay, pri);
            b.set_instances(inv, wrk);
            b.set_instances(shp, wrk);

            b.edge(ord, orch, "Start Saga", blue, EdgeArrowStyle::TwoWay);
            b.edge(orch, pay, "Step 1", emerald, EdgeArrowStyle::TwoWay);
            b.edge(orch, inv, "Step 2", amber, EdgeArrowStyle::TwoWay);
            b.edge(orch, shp, "Step 3", blue, EdgeArrowStyle::TwoWay);
        }
        ("pattern-outbox-cdc", "polling-relay") => {
            let s1 = b.section("1. Producer Service", X1, TOP_Y, W1, H2, blue);
            let svc = b.node("Order Service", "Single ACID Tx", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(svc, pri);

            let s2 = b.section("2. Database + Polling Relay", X2, TOP_Y, W2, H2, emerald);
            let db = b.node("DB + Outbox Table", "Orders + Outbox", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s2);
            let relay = b.node("Relay Worker", "Poll & Mark Sent", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), amber, s2);
            b.set_instances(db, ctl);
            b.set_instances(relay, wrk);

            let s3 = b.section("3. Broker & Consumers", X3_AFTER_W2, TOP_Y, W1, H2, purple);
            let mq = b.node("Message Broker", "Kafka / RabbitMQ", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), purple, s3);
            let cons = b.node("Consumers", "Idempotent Handler", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(cons, wrk);

            b.edge(svc, db, "1 ACID Tx", blue, EdgeArrowStyle::OneWay);
            b.edge(db, relay, "Poll Unsent", amber, EdgeArrowStyle::OneWay);
            b.edge(relay, mq, "Publish", purple, EdgeArrowStyle::OneWay);
            b.edge(mq, cons, "Consume", emerald, EdgeArrowStyle::OneWay);
        }
        ("pattern-outbox-cdc", _) => {
            let s1 = b.section("1. Producer Service", X1, TOP_Y, W1, H2, blue);
            let svc = b.node("Domain Service", "Single ACID Tx", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(svc, pri);

            let s2 = b.section("2. ACID DB & Log-Tailing CDC", X2, TOP_Y, W2, H2, emerald);
            let db = b.node("Postgres + Outbox", "Domain + Outbox WAL", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s2);
            let deb = b.node("Debezium CDC", "Tail DB WAL Stream", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Debezium), amber, s2);
            b.set_instances(db, ctl);

            let s3 = b.section("3. Event Bus & Consumers", X3_AFTER_W2, TOP_Y, W1, H2, purple);
            let kafka = b.node("Apache Kafka", "Outbox Topic", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), purple, s3);
            let cons = b.node("Downstream Svcs", "Idempotent Inbox", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(cons, wrk);

            b.edge(svc, db, "1 ACID Tx", blue, EdgeArrowStyle::OneWay);
            b.edge(db, deb, "WAL Stream", amber, EdgeArrowStyle::OneWay);
            b.edge(deb, kafka, "Publish Event", purple, EdgeArrowStyle::OneWay);
            b.edge(kafka, cons, "Consume", emerald, EdgeArrowStyle::OneWay);
        }
        ("pattern-strangler", _) => {
            let s1 = b.section("1. Clients", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Web / API Clients", "Unchanged Endpoints", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Users), blue, s1);

            let s2 = b.section("2. Strangler Facade & Services", X2, TOP_Y, W2, H2, amber);
            let fac = b.node("Strangler Facade", "Path / Feature Router", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), amber, s2);
            let mod_svc = b.node("Modern Service", "Migrated Domain", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            let leg_svc = b.node("Legacy Monolith", "Remaining Routes", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), slate, s2);
            b.set_instances(mod_svc, pri);
            b.set_instances(leg_svc, wrk);

            let s3 = b.section("3. Split Databases", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let new_db = b.node("Modern DB", "Owned Schema", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            let old_db = b.node("Legacy DB", "Phasing Out", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), slate, s3);
            b.set_instances(new_db, ctl);

            b.edge(cli, fac, "HTTPS", blue, EdgeArrowStyle::OneWay);
            b.edge(fac, mod_svc, "New Routes", emerald, EdgeArrowStyle::OneWay);
            b.edge(fac, leg_svc, "Legacy Routes", slate, EdgeArrowStyle::OneWay);
            b.edge(mod_svc, new_db, "SQL", emerald, EdgeArrowStyle::OneWay);
            b.edge(leg_svc, old_db, "SQL", slate, EdgeArrowStyle::OneWay);
        }
        ("pattern-circuit-breaker", _) => {
            let s1 = b.section("1. Edge Protection", X1, TOP_Y, W1, H2, red);
            let rl = b.node("WAF / Rate Limiter", "Token Bucket Quota", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), red, s1);

            let s2 = b.section("2. Resilient Gateway", X2, TOP_Y, W1, H2, amber);
            let cb = b.node("Circuit Breaker", "Closed/Open/Half", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), amber, s2);
            b.set_instances(cb, pri);

            let s3 = b.section("3. Primary & Fallback", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let core = b.node("Core Service", "Retry + Backoff", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let dlq = b.node("Fallback / DLQ", "Cache + Dead Letter", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::MessageQueue), red, s3);
            b.set_instances(core, ctl);
            b.set_instances(dlq, wrk);

            b.edge(rl, cb, "Allowed Req", red, EdgeArrowStyle::OneWay);
            b.edge(cb, core, "Healthy Call", emerald, EdgeArrowStyle::TwoWay);
            b.edge(cb, dlq, "Open Circuit", red, EdgeArrowStyle::OneWay);
        }
        // --- Backend Engineering Concepts ---
        ("backend-timeout-retry", "hedged-requests") => {
            let s1 = b.section("1. Latency-Sensitive Client", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Client / Caller", "p99 SLA: 150ms", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), blue, s1);

            let s2 = b.section("2. Hedging Coordinator", X2, TOP_Y, W1, H2, amber);
            let hdg = b.node("Hedging Proxy", "Trigger after 80ms", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), amber, s2);
            b.set_instances(hdg, pri);

            let s3 = b.section("3. Replica Race (First Wins)", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let rep1 = b.node("Primary Replica", "Slow Tail (420ms)", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s3);
            let rep2 = b.node("Hedge Replica", "Fast Reply (35ms)", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(rep1, ctl);
            b.set_instances(rep2, wrk);

            b.edge(cli, hdg, "Req (t=0ms)", blue, EdgeArrowStyle::TwoWay);
            b.edge(hdg, rep1, "1st Try (Cancel)", red, EdgeArrowStyle::OneWay);
            b.edge(hdg, rep2, "Hedge t=80ms (Win)", emerald, EdgeArrowStyle::TwoWay);
        }
        ("backend-timeout-retry", _) => {
            let s1 = b.section("1. Request Budget", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Client App", "Total Budget: 2000ms", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), blue, s1);

            let s2 = b.section("2. Deadline Propagation & Retry", X2, TOP_Y, W2, H2, amber);
            let gw = b.node("API Gateway", "Deadline: 1800ms", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), indigo, s2);
            let rty = b.node("Retry + Jitter", "3x Exp Backoff (500ms)", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), amber, s2);
            let fb = b.node("Timeout Fallback", "504 / Stale Cache", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Redis), red, s2);
            b.set_instances(gw, pri);
            b.set_instances(rty, ctl);

            let s3 = b.section("3. Downstream Dependency", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let ds = b.node("Payment / DB", "Connect 100ms / Read 400ms", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(ds, wrk);

            b.edge(cli, gw, "Budget 2000ms", blue, EdgeArrowStyle::TwoWay);
            b.edge(gw, rty, "Rem 1800ms", indigo, EdgeArrowStyle::TwoWay);
            b.edge(rty, ds, "Attempt + Jitter", amber, EdgeArrowStyle::TwoWay);
            b.edge(rty, fb, "Deadline Exceeded", red, EdgeArrowStyle::OneWay);
        }
        ("backend-rate-limiting", "adaptive-concurrency") => {
            let s1 = b.section("1. Mixed Traffic", X1, TOP_Y, W1, H2, blue);
            let hi = b.node("Checkout Traffic", "Priority: CRITICAL", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), emerald, s1);
            let lo = b.node("Analytics / Bots", "Priority: LOW", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), slate, s1);

            let s2 = b.section("2. AIMD Adaptive Limiter", X2, TOP_Y, W1, H2, amber);
            let lim = b.node("Concurrency Guard", "Dynamic In-Flight Cap", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), amber, s2);
            b.set_instances(lim, pri);

            let s3 = b.section("3. Protected Fleet & Shed", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let wrk_n = b.node("Backend Workers", "Healthy p99 < 60ms", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let shed = b.node("Load Shedder", "HTTP 503 + Retry-After", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s3);
            b.set_instances(wrk_n, ctl);
            b.set_instances(shed, wrk);

            b.edge(hi, lim, "High Priority", emerald, EdgeArrowStyle::OneWay);
            b.edge(lo, lim, "Low Priority", slate, EdgeArrowStyle::OneWay);
            b.edge(lim, wrk_n, "Admitted", emerald, EdgeArrowStyle::TwoWay);
            b.edge(lim, shed, "Shed Excess", red, EdgeArrowStyle::OneWay);
        }
        ("backend-rate-limiting", _) => {
            let s1 = b.section("1. API Consumers", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Clients / Tenants", "Burst Spike 5k RPS", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), blue, s1);

            let s2 = b.section("2. Distributed Token Bucket", X2, TOP_Y, W2, H2, red);
            let gw = b.node("Edge Rate Limiter", "Check Quota / Key", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), red, s2);
            let rds = b.node("Redis Counters", "Atomic Lua Script", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), amber, s2);
            let rej = b.node("429 Rejected", "Retry-After Header", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s2);
            b.set_instances(gw, pri);
            b.set_instances(rds, ctl);

            let s3 = b.section("3. Protected API Pool", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let api = b.node("Core API Service", "Steady 1k RPS", C3_W2, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(api, wrk);

            b.edge(cli, gw, "Incoming RPS", blue, EdgeArrowStyle::OneWay);
            b.edge(gw, rds, "Decr Token", amber, EdgeArrowStyle::TwoWay);
            b.edge(gw, api, "Tokens > 0 (Pass)", emerald, EdgeArrowStyle::TwoWay);
            b.edge(gw, rej, "Tokens == 0 (429)", red, EdgeArrowStyle::OneWay);
        }
        ("backend-bulkhead-isolation", "cell-architecture") => {
            let s1 = b.section("1. Global Cell Router", X1, TOP_Y, W1, H2, blue);
            let rtr = b.node("Cell Router", "Consistent Hash(Tenant)", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), blue, s1);

            let s2 = b.section("2. Cell Compute (Isolated)", X2, TOP_Y, W1, H2, indigo);
            let app_a = b.node("Cell A Services", "Tenants A-M (Healthy)", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            let app_b = b.node("Cell B Services", "Tenants N-Z (Fault)", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s2);
            b.set_instances(app_a, pri);
            b.set_instances(app_b, ctl);

            let s3 = b.section("3. Cell Data Shards", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let db_a = b.node("Cell A Database", "Isolated Shard A", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            let db_b = b.node("Cell B Database", "Isolated Shard B", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), amber, s3);
            b.set_instances(db_a, wrk);

            b.edge(rtr, app_a, "Tenants A-M", emerald, EdgeArrowStyle::TwoWay);
            b.edge(rtr, app_b, "Tenants N-Z", red, EdgeArrowStyle::TwoWay);
            b.edge(app_a, db_a, "Cell A SQL", emerald, EdgeArrowStyle::TwoWay);
            b.edge(app_b, db_b, "Cell B SQL", amber, EdgeArrowStyle::TwoWay);
        }
        ("backend-bulkhead-isolation", _) => {
            let s1 = b.section("1. Shared API Entry", X1, TOP_Y, W1, H2, blue);
            let gw = b.node("API Gateway", "Route by Workload", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), blue, s1);

            let s2 = b.section("2. Isolated Resource Pools", X2, TOP_Y, W1, H2, indigo);
            let pool_a = b.node("Payments Pool", "20 Threads (Healthy)", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            let pool_b = b.node("Search / Recs Pool", "10 Threads (Full!)", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s2);
            b.set_instances(pool_a, pri);
            b.set_instances(pool_b, ctl);

            let s3 = b.section("3. Downstream Services", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let pay = b.node("Payment Service", "Fast 25ms", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Storage), emerald, s3);
            let rec = b.node("Slow Recs Engine", "Stalled 5000ms", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s3);
            b.set_instances(pay, wrk);

            b.edge(gw, pool_a, "/checkout", emerald, EdgeArrowStyle::TwoWay);
            b.edge(gw, pool_b, "/recommend", red, EdgeArrowStyle::TwoWay);
            b.edge(pool_a, pay, "Isolated OK", emerald, EdgeArrowStyle::TwoWay);
            b.edge(pool_b, rec, "Saturated (Contained)", red, EdgeArrowStyle::OneWay);
        }
        ("backend-idempotency", "distributed-lock") => {
            let s1 = b.section("1. Competing Workers", X1, TOP_Y, W1, H2, blue);
            let w1 = b.node("Worker 1 (GC Pause)", "Stale Token #33", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s1);
            let w2 = b.node("Worker 2 (Active)", "Fresh Token #34", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s1);

            let s2 = b.section("2. Lock & Fencing Guard", X2, TOP_Y, W1, H2, amber);
            let lck = b.node("etcd / Redlock", "Lease + Monotonic #", C2A, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), amber, s2);
            let grd = b.node("Fencing Validator", "Check token > last", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), indigo, s2);
            b.set_instances(lck, pri);
            b.set_instances(grd, ctl);

            let s3 = b.section("3. Fenced Storage Layer", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let rej = b.node("Stale Write Rejected", "Token #33 < #34", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s3);
            let db = b.node("Storage Engine", "Commit Token #34", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(db, wrk);

            b.edge(w1, lck, "Expired #33", red, EdgeArrowStyle::OneWay);
            b.edge(w2, grd, "Write #34", emerald, EdgeArrowStyle::TwoWay);
            b.edge(lck, grd, "Issue #34", amber, EdgeArrowStyle::OneWay);
            b.edge(lck, rej, "Reject #33", red, EdgeArrowStyle::OneWay);
            b.edge(grd, db, "Valid #34 (OK)", emerald, EdgeArrowStyle::TwoWay);
        }
        ("backend-idempotency", _) => {
            let s1 = b.section("1. Retrying Client", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Mobile / Web Client", "Idempotency-Key: uuid", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), blue, s1);

            let s2 = b.section("2. Idempotent API & Dedupe Store", X2, TOP_Y, W2, H2, emerald);
            let api = b.node("Payment API", "Check Key Before Exec", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s2);
            let st = b.node("Idempotency Store", "Key -> Locked / Result", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), amber, s2);
            let dup = b.node("Cached 200 OK", "Safe Replay (No Dup)", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), emerald, s2);
            b.set_instances(api, pri);
            b.set_instances(st, ctl);

            let s3 = b.section("3. Exactly-Once Execution", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let psp = b.node("Ledger / PSP", "Charged Exactly Once", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(psp, wrk);

            b.edge(cli, api, "POST + Key (Retry)", blue, EdgeArrowStyle::TwoWay);
            b.edge(api, st, "SETNX / Lookup", amber, EdgeArrowStyle::TwoWay);
            b.edge(api, psp, "First Call Only", emerald, EdgeArrowStyle::TwoWay);
            b.edge(st, dup, "Duplicate -> Replay", emerald, EdgeArrowStyle::OneWay);
        }
        ("backend-caching-patterns", "write-through-behind") => {
            let s1 = b.section("1. Write-Heavy Service", X1, TOP_Y, W1, H2, blue);
            let app = b.node("App Service", "High Write RPS", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(app, pri);

            let s2 = b.section("2. Cache & Async Buffer", X2, TOP_Y, W2, H2, amber);
            let rds = b.node("Redis Cache", "Sub-ms Ack", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            let mq = b.node("Write-Behind Queue", "Coalesce & Batch", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), amber, s2);
            b.set_instances(rds, ctl);

            let s3 = b.section("3. Durable Primary DB", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("Primary Postgres", "Batched Bulk Upsert", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(db, wrk);

            b.edge(app, rds, "1. Write (0.8ms)", blue, EdgeArrowStyle::TwoWay);
            b.edge(rds, mq, "2. Enqueue Dirty Key", amber, EdgeArrowStyle::OneWay);
            b.edge(mq, db, "3. Async Batch Flush", emerald, EdgeArrowStyle::OneWay);
        }
        ("backend-caching-patterns", _) => {
            let s1 = b.section("1. Hot-Key Expiry Spike", X1, TOP_Y, W1, H2, red);
            let herd = b.node("1,000 Concurrent Reqs", "Same Expired Key", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), red, s1);

            let s2 = b.section("2. Singleflight + Cache", X2, TOP_Y, W2, H2, indigo);
            let sf = b.node("Singleflight Group", "Coalesce to 1 Flight", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), indigo, s2);
            let rds = b.node("Redis Cache", "Hit / Repopulate TTL", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), amber, s2);
            let ldr = b.node("Single Loader", "1 In-Flight Fetch", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s2);
            b.set_instances(sf, pri);
            b.set_instances(rds, ctl);

            let s3 = b.section("3. Protected Database", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("Primary Database", "Only 1 Query (Safe!)", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(db, wrk);

            b.edge(herd, sf, "1,000x Miss", red, EdgeArrowStyle::TwoWay);
            b.edge(sf, rds, "Check / Set TTL", amber, EdgeArrowStyle::TwoWay);
            b.edge(sf, ldr, "1x Leader", indigo, EdgeArrowStyle::TwoWay);
            b.edge(ldr, db, "1x DB Query", emerald, EdgeArrowStyle::TwoWay);
        }
        // --- Database Design Templates ---
        ("db-sharding-partitioning", "time-partitioning") => {
            let s1 = b.section("1. High-Volume Ingest", X1, TOP_Y, W1, H2, blue);
            let app = b.node("Event Writers", "Append-Only Logs", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. Partitioned Parent Table", X2, TOP_Y, W1, H2, indigo);
            let par = b.node("events (Parent)", "RANGE (created_at)", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), indigo, s2);
            b.set_instances(par, pri);

            let s3 = b.section("3. Hot & Cold Partitions", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let hot = b.node("events_2027_01", "Hot NVMe + Indexes", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            let cold = b.node("events_archive", "Cold S3 Parquet", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), amber, s3);
            b.set_instances(hot, ctl);
            b.set_instances(cold, wrk);

            b.edge(app, par, "INSERT", blue, EdgeArrowStyle::OneWay);
            b.edge(par, hot, "Current Month", emerald, EdgeArrowStyle::TwoWay);
            b.edge(par, cold, "Detach > 90d", amber, EdgeArrowStyle::OneWay);
        }
        ("db-sharding-partitioning", _) => {
            let s1 = b.section("1. Application Tier", X1, TOP_Y, W1, H2, blue);
            let app = b.node("App Services", "tenant_id in Query", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. Shard Router", X2, TOP_Y, W1, H2, indigo);
            let rtr = b.node("Shard Proxy", "hash(tenant_id) % N", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), indigo, s2);
            b.set_instances(rtr, pri);

            let s3 = b.section("3. Horizontal DB Shards", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let sh0 = b.node("Shard 0 (Primary)", "Buckets 0..33%", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            let sh1 = b.node("Shard 1 (Primary)", "Buckets 34..100%", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(sh0, ctl);
            b.set_instances(sh1, wrk);

            b.edge(app, rtr, "SQL + Shard Key", blue, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sh0, "Hash -> Shard 0", emerald, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sh1, "Hash -> Shard 1", emerald, EdgeArrowStyle::TwoWay);
        }
        ("db-replication-ha", "multi-primary") => {
            let s1 = b.section("1. Regional Apps", X1, TOP_Y, W1, H2, blue);
            let ap_a = b.node("US-East App", "Local Write 8ms", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            let ap_b = b.node("AP-South App", "Local Write 9ms", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s1);

            let s2 = b.section("2. Active-Active Primaries", X2, TOP_Y, W1, H2, emerald);
            let db_a = b.node("Primary DB (US)", "RW + LWW Clock", C2A, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            let db_b = b.node("Primary DB (AP)", "RW + LWW Clock", C2A, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            b.set_instances(db_a, pri);
            b.set_instances(db_b, ctl);

            let s3 = b.section("3. Conflict Resolver", X3_AFTER_W1, TOP_Y, W1, H2, amber);
            let crdt = b.node("Sync & Conflict Log", "CRDT / LWW Merge", C3_W1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Debezium), amber, s3);
            b.set_instances(crdt, wrk);

            b.edge(ap_a, db_a, "Local RW", blue, EdgeArrowStyle::TwoWay);
            b.edge(ap_b, db_b, "Local RW", indigo, EdgeArrowStyle::TwoWay);
            b.edge(db_a, db_b, "Bi-Dir Sync", emerald, EdgeArrowStyle::TwoWay);
            b.edge(db_a, crdt, "Change Log", amber, EdgeArrowStyle::OneWay);
            b.edge(db_b, crdt, "Change Log", amber, EdgeArrowStyle::OneWay);
        }
        ("db-replication-ha", _) => {
            let s1 = b.section("1. Read/Write Router", X1, TOP_Y, W1, H2, blue);
            let prx = b.node("DB Proxy / Router", "Split Writes vs Reads", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), blue, s1);
            b.set_instances(prx, pri);

            let s2 = b.section("2. Primary (Leader)", X2, TOP_Y, W1, H2, emerald);
            let pri_db = b.node("Primary Postgres", "INSERT / UPDATE / WAL", C2A, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            let stby = b.node("Sync Standby", "Hot Failover (RPO=0)", C2A, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), indigo, s2);
            b.set_instances(pri_db, ctl);

            let s3 = b.section("3. Read Replicas", X3_AFTER_W1, TOP_Y, W1, H2, amber);
            let rep = b.node("Read Replicas", "SELECT Scale-Out", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), amber, s3);
            let mon = b.node("Failover Manager", "Patroni / Health Check", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), slate, s3);
            b.set_instances(rep, wrk);

            b.edge(prx, pri_db, "Writes (RW)", emerald, EdgeArrowStyle::TwoWay);
            b.edge(pri_db, stby, "Sync WAL", indigo, EdgeArrowStyle::OneWay);
            b.edge(pri_db, rep, "Async WAL Stream", amber, EdgeArrowStyle::OneWay);
            b.edge(stby, mon, "Heartbeat", slate, EdgeArrowStyle::TwoWay);
        }
        ("db-connection-pooling", "oltp-olap-split") => {
            let s1 = b.section("1. Transactional App", X1, TOP_Y, W1, H2, blue);
            let app = b.node("Core App API", "Low-Latency OLTP", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(app, pri);

            let s2 = b.section("2. OLTP Primary + CDC", X2, TOP_Y, W2, H2, emerald);
            let oltp = b.node("Postgres (OLTP)", "Row Store + B-Tree", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            let cdc = b.node("Debezium + Kafka", "WAL Change Stream", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Debezium), amber, s2);
            b.set_instances(cdc, ctl);

            let s3 = b.section("3. Analytical Store", X3_AFTER_W2, TOP_Y, W1, H2, indigo);
            let olap = b.node("ClickHouse (OLAP)", "Columnar Aggregations", C3_W2, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), indigo, s3);
            b.set_instances(olap, wrk);

            b.edge(app, oltp, "Point Queries", blue, EdgeArrowStyle::TwoWay);
            b.edge(oltp, cdc, "Tail WAL", amber, EdgeArrowStyle::OneWay);
            b.edge(cdc, olap, "Stream Inserts", indigo, EdgeArrowStyle::OneWay);
        }
        ("db-connection-pooling", _) => {
            let s1 = b.section("1. Stateless App Fleet", X1, TOP_Y, W1, H2, blue);
            let pods = b.node("500 App Pods", "5,000 Client Conns", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(pods, pri);

            let s2 = b.section("2. Transaction Pooler", X2, TOP_Y, W1, H2, amber);
            let pgb = b.node("PgBouncer Pool", "Multiplex -> 50 Conns", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), amber, s2);
            b.set_instances(pgb, ctl);

            let s3 = b.section("3. Protected Database", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let db = b.node("Postgres Primary", "50 Active Backend Slots", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            let rep = b.node("Read Replica", "Pooled Read Slots", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), indigo, s3);
            b.set_instances(db, wrk);

            b.edge(pods, pgb, "5,000 Short Tx", blue, EdgeArrowStyle::TwoWay);
            b.edge(pgb, db, "30 Write Conns", emerald, EdgeArrowStyle::TwoWay);
            b.edge(pgb, rep, "20 Read Conns", indigo, EdgeArrowStyle::TwoWay);
        }
        ("db-schema-modeling", "indexing-btree-gin") => {
            const EW: f32 = 250.0;
            const SW: f32 = EW + PAD_X * 2.0;
            const SX1: f32 = 40.0;
            const SX2: f32 = SX1 + SW + SEC_GAP;
            const SX3: f32 = SX2 + SW + SEC_GAP;
            const SH: f32 = 340.0;
            let s1 = b.section("1. Core Table (Heap)", SX1, TOP_Y, SW, SH, blue);
            let tbl = b.node(
                "orders",
                "PK | id | bigint | NOT NULL\nFK | tenant_id | uuid | NOT NULL\nUQ | order_no | varchar(32) | NOT NULL\nIDX | status | varchar(16) | WHERE open\nGIN | payload | jsonb | tags/meta\n- | total_cents | bigint | >= 0\nIDX | created_at | timestamptz | DESC",
                SX1 + PAD_X,
                TOP_Y + 75.0,
                EW,
                190.0,
                ShapeKind::ErTable,
                None,
                blue,
                s1,
            );
            b.set_instances(tbl, pri);

            let s2 = b.section("2. B-Tree & Partial Indexes", SX2, TOP_Y, SW, SH, emerald);
            let btree = b.node(
                "idx_orders_tenant_created",
                "BTREE | (tenant_id, created_at DESC)\nIDX | INCLUDE (total_cents) | Covering\n- | Index-Only Scan | 0 Heap Fetches",
                SX2 + PAD_X,
                TOP_Y + 52.0,
                EW,
                112.0,
                ShapeKind::ErTable,
                None,
                emerald,
                s2,
            );
            let partial = b.node(
                "idx_orders_open_partial",
                "IDX | (tenant_id, status) | Partial\nCHK | WHERE status = 'open' | 5% Rows\n- | Tiny Index Footprint | Fast Queue",
                SX2 + PAD_X,
                TOP_Y + 194.0,
                EW,
                112.0,
                ShapeKind::ErTable,
                None,
                amber,
                s2,
            );
            b.set_instances(btree, ctl);

            let s3 = b.section("3. JSONB & Full-Text GIN", SX3, TOP_Y, SW, SH, indigo);
            let gin = b.node(
                "idx_orders_payload_gin",
                "GIN | payload jsonb_path_ops | Inverted\nIDX | @> containment | O(log N)\n- | Fast Nested Key Lookup | Async",
                SX3 + PAD_X,
                TOP_Y + 114.0,
                EW,
                112.0,
                ShapeKind::ErTable,
                None,
                indigo,
                s3,
            );
            b.set_instances(gin, wrk);

            b.edge(tbl, btree, "Covering B-Tree", emerald, EdgeArrowStyle::OneWay);
            b.edge(tbl, partial, "Partial Filter", amber, EdgeArrowStyle::OneWay);
            b.edge(btree, gin, "Combined Plan", indigo, EdgeArrowStyle::OneWay);
        }
        ("db-schema-modeling", "star-schema") => {
            const EW: f32 = 248.0;
            const SW: f32 = EW + PAD_X * 2.0;
            const SX1: f32 = 40.0;
            const SX2: f32 = SX1 + SW + SEC_GAP;
            const SX3: f32 = SX2 + SW + SEC_GAP;
            const SH: f32 = 356.0;
            let s1 = b.section("1. Dimension Tables", SX1, TOP_Y, SW, SH, blue);
            let dc = b.node(
                "dim_customer",
                "PK | customer_sk | bigint | Surrogate\nUQ | customer_id | uuid | Natural\nIDX | tier | varchar(16) |\n- | country_code | char(2) |",
                SX1 + PAD_X,
                TOP_Y + 52.0,
                EW,
                126.0,
                ShapeKind::ErTable,
                None,
                blue,
                s1,
            );
            let dp = b.node(
                "dim_product",
                "PK | product_sk | bigint | Surrogate\nUQ | sku | varchar(32) |\nIDX | category | varchar(48) |\n- | unit_cost | decimal(10,2) |",
                SX1 + PAD_X,
                TOP_Y + 202.0,
                EW,
                126.0,
                ShapeKind::ErTable,
                None,
                indigo,
                s1,
            );

            let s2 = b.section("2. Central Fact Table", SX2, TOP_Y, SW, SH, amber);
            let fct = b.node(
                "fact_sales",
                "PK | sale_id | bigint |\nFK | customer_sk | bigint | -> dim_cust\nFK | product_sk | bigint | -> dim_prod\nIDX | date_key | int | Partition\n- | qty | int |\n- | net_amount | decimal(12,2) |",
                SX2 + PAD_X,
                TOP_Y + 94.0,
                EW,
                168.0,
                ShapeKind::ErTable,
                None,
                amber,
                s2,
            );
            b.set_instances(fct, pri);

            let s3 = b.section("3. BI & Reporting", SX3, TOP_Y, W1, SH, emerald);
            let bi = b.node("BI Dashboards", "Fast Star Joins", SX3 + PAD_X, TOP_Y + 134.0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), emerald, s3);
            b.set_instances(bi, ctl);

            b.edge(dc, fct, "1 : N (FK)", blue, EdgeArrowStyle::OneWay);
            b.edge(dp, fct, "1 : N (FK)", indigo, EdgeArrowStyle::OneWay);
            b.edge(fct, bi, "GROUP BY / Rollup", emerald, EdgeArrowStyle::OneWay);
        }
        ("db-schema-modeling", _) => {
            const EW: f32 = 248.0;
            const SW: f32 = EW + PAD_X * 2.0;
            const SX1: f32 = 40.0;
            const SX2: f32 = SX1 + SW + SEC_GAP;
            const SX3: f32 = SX2 + SW + SEC_GAP;
            const SH: f32 = 380.0;
            let s1 = b.section("1. Core Entities", SX1, TOP_Y, SW, SH, blue);
            let usr = b.node(
                "users",
                "PK | id | uuid | NOT NULL\nUQ | email | varchar(255) | NOT NULL\nIDX | created_at | timestamptz | DESC\n- | full_name | varchar(120) |",
                SX1 + PAD_X,
                TOP_Y + 52.0,
                EW,
                132.0,
                ShapeKind::ErTable,
                None,
                blue,
                s1,
            );
            let prd = b.node(
                "products",
                "PK | id | uuid | NOT NULL\nUQ | sku | varchar(48) | NOT NULL\nIDX | category_id | int |\n- | price_cents | bigint | >= 0",
                SX1 + PAD_X,
                TOP_Y + 216.0,
                EW,
                132.0,
                ShapeKind::ErTable,
                None,
                indigo,
                s1,
            );

            let s2 = b.section("2. Transactional Tables", SX2, TOP_Y, SW, SH, emerald);
            let ord = b.node(
                "orders",
                "PK | id | uuid | NOT NULL\nFK | user_id | uuid | -> users.id\nIDX | (user_id, created_at) | B-Tree\n- | status | varchar(24) | 'paid'\n- | total_cents | bigint |",
                SX2 + PAD_X,
                TOP_Y + 52.0,
                EW,
                148.0,
                ShapeKind::ErTable,
                None,
                emerald,
                s2,
            );
            let itm = b.node(
                "order_items",
                "PK | id | bigint | Identity\nFK | order_id | uuid | -> orders.id\nFK | product_id | uuid | -> products.id\nUQ | (order_id, product_id) |\n- | qty | int | > 0",
                SX2 + PAD_X,
                TOP_Y + 216.0,
                EW,
                148.0,
                ShapeKind::ErTable,
                None,
                amber,
                s2,
            );
            b.set_instances(ord, pri);
            b.set_instances(itm, ctl);

            let s3 = b.section("3. Payments & Audit", SX3, TOP_Y, SW, SH, slate);
            let pay = b.node(
                "payments",
                "PK | id | uuid | NOT NULL\nFK | order_id | uuid | -> orders.id\nUQ | psp_tx_id | varchar(64) |\nIDX | paid_at | timestamptz | DESC\n- | amount_cents | bigint |",
                SX3 + PAD_X,
                TOP_Y + 52.0,
                EW,
                148.0,
                ShapeKind::ErTable,
                None,
                slate,
                s3,
            );
            b.set_instances(pay, wrk);

            b.edge(usr, ord, "1 : N (FK)", blue, EdgeArrowStyle::OneWay);
            b.edge(ord, itm, "1 : N (FK)", emerald, EdgeArrowStyle::OneWay);
            b.edge(prd, itm, "1 : N (FK)", indigo, EdgeArrowStyle::OneWay);
            b.edge(ord, pay, "1 : 1 (FK)", slate, EdgeArrowStyle::OneWay);
        }
        // --- Data & Lakehouse ---
        ("lakehouse-medallion", "streaming-lakehouse") => {
            let s1 = b.section("1. Streaming Ingest", X1, TOP_Y, W1, H2, blue);
            let kfk = b.node("Apache Kafka", "Raw Event Topics", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kafka), blue, s1);

            let s2 = b.section("2. Stream Lakehouse (Iceberg)", X2, TOP_Y, W2, H2, amber);
            let flk = b.node("Apache Flink", "Clean & Enrich", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsFlink), indigo, s2);
            let sil = b.node("Silver Tables", "Cleaned Iceberg", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), amber, s2);
            let gld = b.node("Gold Tables", "Aggregated Marts", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            b.set_instances(flk, pri);
            b.set_instances(sil, ctl);

            let s3 = b.section("3. Analytics & AI", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let bi = b.node("BI & ML Serving", "SQL / Dashboards", C3_W2, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), emerald, s3);
            b.set_instances(bi, wrk);

            b.edge(kfk, flk, "Stream", blue, EdgeArrowStyle::OneWay);
            b.edge(flk, sil, "Upsert", amber, EdgeArrowStyle::OneWay);
            b.edge(sil, gld, "Rollup", emerald, EdgeArrowStyle::OneWay);
            b.edge(gld, bi, "Query", emerald, EdgeArrowStyle::TwoWay);
        }
        ("lakehouse-medallion", _) => {
            let s1 = b.section("1. Raw Sources", X1, TOP_Y, W1, H2, blue);
            let src = b.node("OLTP / SaaS / Files", "Raw Data Feeds", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, s1);

            let s2 = b.section("2. Medallion Lakehouse (Spark)", X2, TOP_Y, W2, H2, amber);
            let brz = b.node("Bronze Layer", "Raw Immutable", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::ApacheSpark), amber, s2);
            let sil = b.node("Silver Layer", "Cleaned & Joined", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), indigo, s2);
            let gld = b.node("Gold Layer", "Business Marts", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            b.set_instances(brz, pri);
            b.set_instances(sil, ctl);

            let s3 = b.section("3. Consumption", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let bi = b.node("BI & ML Models", "PowerBI / Tableau", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), emerald, s3);
            b.set_instances(bi, wrk);

            b.edge(src, brz, "Ingest", blue, EdgeArrowStyle::OneWay);
            b.edge(brz, sil, "Spark Clean", indigo, EdgeArrowStyle::OneWay);
            b.edge(sil, gld, "Aggregate", emerald, EdgeArrowStyle::OneWay);
            b.edge(gld, bi, "Serve", emerald, EdgeArrowStyle::TwoWay);
        }
        ("modern-data-stack", "airflow-etl") => {
            let s1 = b.section("1. Orchestration", X1, TOP_Y, W1, H2, blue);
            let af = b.node("Apache Airflow", "Scheduled DAGs", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Airflow), blue, s1);
            b.set_instances(af, pri);

            let s2 = b.section("2. Lake & Cloud Warehouse", X2, TOP_Y, W2, H2, indigo);
            let lake = b.node("Cloud Data Lake", "S3 / GCS Parquet", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), amber, s2);
            let wh = b.node("Cloud Warehouse", "Snowflake / BigQuery", C2B, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Snowflake), indigo, s2);
            b.set_instances(wh, ctl);

            let s3 = b.section("3. BI & ML", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let bi = b.node("BI Dashboards", "Executive Reports", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), emerald, s3);
            let ml = b.node("ML Feature Store", "Model Training", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AiModel), purple, s3);
            b.set_instances(bi, wrk);

            b.edge(af, lake, "Extract", blue, EdgeArrowStyle::OneWay);
            b.edge(lake, wh, "Load & SQL", indigo, EdgeArrowStyle::OneWay);
            b.edge(wh, bi, "Metrics", emerald, EdgeArrowStyle::OneWay);
            b.edge(wh, ml, "Features", purple, EdgeArrowStyle::OneWay);
        }
        ("modern-data-stack", _) => {
            let s1 = b.section("1. ELT Ingestion", X1, TOP_Y, W1, H2, blue);
            let elt = b.node("Fivetran / Airbyte", "Managed Connectors", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(elt, pri);

            let s2 = b.section("2. Warehouse & dbt Transform", X2, TOP_Y, W2, H2, indigo);
            let raw = b.node("Cloud Warehouse", "Snowflake / BigQuery", C2A, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Snowflake), indigo, s2);
            let dbt = b.node("dbt Models", "SQL Tests & Lineage", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Dbt), amber, s2);
            b.set_instances(raw, ctl);

            let s3 = b.section("3. Analytics", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let bi = b.node("BI & Reverse ETL", "Looker / PowerBI", C3_W2, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), emerald, s3);
            b.set_instances(bi, wrk);

            b.edge(elt, raw, "ELT Raw", blue, EdgeArrowStyle::OneWay);
            b.edge(raw, dbt, "Transform", amber, EdgeArrowStyle::TwoWay);
            b.edge(dbt, bi, "Data Marts", emerald, EdgeArrowStyle::OneWay);
        }
        // --- Cloud & High Availability ---
        ("multi-region-dr", "active-passive") => {
            let s1 = b.section("1. Global Traffic", X1, TOP_Y, W1, H2, blue);
            let dns = b.node("Global DNS / GSLB", "Health Check Failover", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Dns), blue, s1);

            let s2 = b.section("2. Primary & Standby Regions", X2, TOP_Y, W1, H2, indigo);
            let r_a = b.node("Region A (Primary)", "100% Active Cluster", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), emerald, s2);
            let r_b = b.node("Region B (Standby)", "Warm DR Cluster", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), amber, s2);
            b.set_instances(r_a, pri);
            b.set_instances(r_b, wrk);

            let s3 = b.section("3. Cross-Region Data", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let db_a = b.node("Primary DB", "Read / Write", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            let db_b = b.node("DR Replica DB", "Async Promote Ready", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), amber, s3);
            b.set_instances(db_a, ctl);

            b.edge(dns, r_a, "Active", emerald, EdgeArrowStyle::OneWay);
            b.edge(dns, r_b, "Failover", amber, EdgeArrowStyle::OneWay);
            b.edge(r_a, db_a, "R/W", emerald, EdgeArrowStyle::TwoWay);
            b.edge(db_a, db_b, "Async Sync", purple, EdgeArrowStyle::OneWay);
            b.edge(r_b, db_b, "DR Read", amber, EdgeArrowStyle::TwoWay);
        }
        ("multi-region-dr", _) => {
            let s1 = b.section("1. Global Edge", X1, TOP_Y, W1, H2, blue);
            let dns = b.node("Global DNS + CDN", "Geo-Latency Routing", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), blue, s1);

            let s2 = b.section("2. Active-Active Regions", X2, TOP_Y, W1, H2, indigo);
            let r_a = b.node("Region A (US/EU)", "Active Compute", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), indigo, s2);
            let r_b = b.node("Region B (APAC)", "Active Compute", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), indigo, s2);
            b.set_instances(r_a, pri);
            b.set_instances(r_b, wrk);

            let s3 = b.section("3. Global Database", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let gdb = b.node("Global Distributed DB", "Cockroach / Spanner", C3_W1, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(gdb, ctl);

            b.edge(dns, r_a, "Geo A", blue, EdgeArrowStyle::OneWay);
            b.edge(dns, r_b, "Geo B", blue, EdgeArrowStyle::OneWay);
            b.edge(r_a, gdb, "Local R/W", emerald, EdgeArrowStyle::TwoWay);
            b.edge(r_b, gdb, "Local R/W", emerald, EdgeArrowStyle::TwoWay);
        }
        ("aws-serverless", "rest-lambda") => {
            let s1 = b.section("1. Edge & API", X1, TOP_Y, W1, H2, amber);
            let cf = b.node("CloudFront CDN", "Static + Edge Cache", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsCloudFront), blue, s1);
            let gw = b.node("API Gateway", "REST / HTTP API", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), amber, s1);

            let s2 = b.section("2. Serverless Compute", X2, TOP_Y, W1, H2, amber);
            let lam = b.node("AWS Lambda", "Stateless Functions", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), amber, s2);
            b.set_instances(lam, pri);

            let s3 = b.section("3. Managed Storage", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let s3_b = b.node("Amazon S3", "Assets & Uploads", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsS3), emerald, s3);
            let ddb = b.node("DynamoDB", "Single-Digit ms NoSQL", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsDynamoDb), indigo, s3);
            b.set_instances(ddb, ctl);

            b.edge(cf, gw, "/api/*", blue, EdgeArrowStyle::OneWay);
            b.edge(gw, lam, "Invoke", amber, EdgeArrowStyle::OneWay);
            b.edge(lam, s3_b, "Objects", emerald, EdgeArrowStyle::TwoWay);
            b.edge(lam, ddb, "Put/Get", indigo, EdgeArrowStyle::TwoWay);
        }
        ("aws-serverless", _) => {
            let s1 = b.section("1. Edge Entry", X1, TOP_Y, W1, H2, amber);
            let gw = b.node("API Gateway", "HTTP API + Auth", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsApiGateway), amber, s1);

            let s2 = b.section("2. Event-Driven Serverless", X2, TOP_Y, W2, H2, amber);
            let api_fn = b.node("Ingest Lambda", "Validate & Enqueue", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), amber, s2);
            let bus = b.node("EventBridge / SQS", "Async Buffering", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::MessageQueue), purple, s2);
            let wrk_fn = b.node("Worker Lambda", "Process Batch", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsLambda), indigo, s2);
            b.set_instances(api_fn, pri);
            b.set_instances(wrk_fn, wrk);

            let s3 = b.section("3. Serverless Data", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let ddb = b.node("DynamoDB", "On-Demand Tables", C3_W2, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsDynamoDb), emerald, s3);
            b.set_instances(ddb, ctl);

            b.edge(gw, api_fn, "HTTPS", amber, EdgeArrowStyle::OneWay);
            b.edge(api_fn, bus, "Publish", purple, EdgeArrowStyle::OneWay);
            b.edge(bus, wrk_fn, "Trigger", indigo, EdgeArrowStyle::OneWay);
            b.edge(wrk_fn, ddb, "Persist", emerald, EdgeArrowStyle::OneWay);
        }
        ("service-mesh", _) => {
            let s1 = b.section("1. Mesh Ingress", X1, TOP_Y, W1, H2, blue);
            let igw = b.node("Istio Ingress GW", "mTLS Edge Termination", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), blue, s1);
            b.set_instances(igw, wrk);

            let s2 = b.section("2. Service Mesh (Envoy Sidecars)", X2, TOP_Y, W2, H2, indigo);
            let istiod = b.node("Istio Control Plane", "CA Certs + xDS Config", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Istio), purple, s2);
            let svc_a = b.node("Service A + Envoy", "mTLS Sidecar Proxy", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Istio), indigo, s2);
            let svc_b = b.node("Service B + Envoy", "mTLS Sidecar Proxy", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Istio), indigo, s2);
            b.set_instances(istiod, ctl);
            b.set_instances(svc_a, pri);
            b.set_instances(svc_b, pri);

            let s3 = b.section("3. Mesh Telemetry", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let obs = b.node("Prometheus / Kiali", "Mesh Graph & Metrics", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Grafana), emerald, s3);

            b.edge(igw, svc_a, "mTLS", blue, EdgeArrowStyle::OneWay);
            b.edge(istiod, svc_a, "xDS/Certs", purple, EdgeArrowStyle::OneWay);
            b.edge(svc_a, svc_b, "mTLS East-West", indigo, EdgeArrowStyle::TwoWay);
            b.edge(svc_b, obs, "Metrics", emerald, EdgeArrowStyle::OneWay);
        }
        // --- API & Messaging ---
        ("graphql-federation", _) => {
            let s1 = b.section("1. Clients", X1, TOP_Y, W1, H3, blue);
            let cli = b.node("Web / Mobile Apps", "Single GraphQL Query", C1, R1, NW, NH, ShapeKind::BrowserWindow, Some(SymbolIcon::Users), blue, s1);

            let s2 = b.section("2. Supergraph Router", X2, TOP_Y, W1, H3, purple);
            let rtr = b.node("Apollo Router", "Query Planner + Auth", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::GraphQl), purple, s2);
            b.set_instances(rtr, pri);

            let s3 = b.section("3. Domain Subgraphs", X3_AFTER_W1, TOP_Y, W1, H3, emerald);
            let sg1 = b.node("Users Subgraph", "Identity Schema", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s3);
            let sg2 = b.node("Orders Subgraph", "Checkout Schema", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let sg3 = b.node("Products Subgraph", "Catalog Schema", C3_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), amber, s3);
            b.set_instances(sg1, ctl);
            b.set_instances(sg2, ctl);
            b.set_instances(sg3, wrk);

            b.edge(cli, rtr, "GraphQL", purple, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sg1, "Subquery", blue, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sg2, "Subquery", emerald, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sg3, "Subquery", amber, EdgeArrowStyle::TwoWay);
        }
        ("rabbitmq-amqp", "fanout-pubsub") => {
            let s1 = b.section("1. Publishers", X1, TOP_Y, W1, H2, blue);
            let pub_n = b.node("Publisher Service", "AMQP Publish", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. RabbitMQ (Fanout Exchange)", X2, TOP_Y, W2, H2, amber);
            let ex = b.node("Fanout Exchange", "Broadcast to All", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::RabbitMq), amber, s2);
            let q1 = b.node("Email Queue", "Bound Queue A", C2B, R0, NW, NH, ShapeKind::Queue, Some(SymbolIcon::MessageQueue), indigo, s2);
            let q2 = b.node("Audit Queue", "Bound Queue B", C2B, R1, NW, NH, ShapeKind::Queue, Some(SymbolIcon::MessageQueue), emerald, s2);
            b.set_instances(ex, pri);

            let s3 = b.section("3. Subscribers", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let w1 = b.node("Email Workers", "Send Notifications", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s3);
            let w2 = b.node("Audit Workers", "Compliance Log", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(w1, wrk);
            b.set_instances(w2, wrk);

            b.edge(pub_n, ex, "Publish", blue, EdgeArrowStyle::OneWay);
            b.edge(ex, q1, "Broadcast", indigo, EdgeArrowStyle::OneWay);
            b.edge(ex, q2, "Broadcast", emerald, EdgeArrowStyle::OneWay);
            b.edge(q1, w1, "Consume", indigo, EdgeArrowStyle::OneWay);
            b.edge(q2, w2, "Consume", emerald, EdgeArrowStyle::OneWay);
        }
        ("rabbitmq-amqp", _) => {
            let s1 = b.section("1. Publishers", X1, TOP_Y, W1, H2, blue);
            let pub_n = b.node("Order Producer", "Routing Keys", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. RabbitMQ (Topic + DLQ)", X2, TOP_Y, W2, H2, amber);
            let ex = b.node("Topic Exchange", "order.* / payment.*", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::RabbitMq), amber, s2);
            let q_main = b.node("Work Queue", "Prefetch + Ack", C2B, R0, NW, NH, ShapeKind::Queue, Some(SymbolIcon::MessageQueue), emerald, s2);
            let q_dlq = b.node("Dead-Letter Queue", "Failed / Expired", C2B, R1, NW, NH, ShapeKind::Queue, Some(SymbolIcon::MessageQueue), red, s2);
            b.set_instances(ex, pri);
            b.set_instances(q_main, ctl);

            let s3 = b.section("3. Workers & Replay", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let wrk_n = b.node("Worker Pool", "Process & Ack", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            let ops = b.node("DLQ Inspector", "Alert & Replay", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s3);
            b.set_instances(wrk_n, wrk);

            b.edge(pub_n, ex, "AMQP", blue, EdgeArrowStyle::OneWay);
            b.edge(ex, q_main, "Route Key", emerald, EdgeArrowStyle::OneWay);
            b.edge(q_main, q_dlq, "Nack / TTL", red, EdgeArrowStyle::OneWay);
            b.edge(q_main, wrk_n, "Consume", emerald, EdgeArrowStyle::OneWay);
            b.edge(q_dlq, ops, "Inspect", red, EdgeArrowStyle::OneWay);
        }
        ("webhook-delivery", _) => {
            let s1 = b.section("1. Event Ingestion", X1, TOP_Y, W1, H2, blue);
            let api = b.node("Webhook API", "Store & Enqueue", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Api), blue, s1);
            b.set_instances(api, pri);

            let s2 = b.section("2. Queue & Delivery Workers", X2, TOP_Y, W2, H2, indigo);
            let q = b.node("Delivery Queue", "Rate-Limited FIFO", C2A, RM2, NW, NH, ShapeKind::Queue, Some(SymbolIcon::MessageQueue), purple, s2);
            let w = b.node("Delivery Workers", "HMAC Sign + Backoff", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Webhook), indigo, s2);
            b.set_instances(q, ctl);
            b.set_instances(w, wrk);

            let s3 = b.section("3. Targets & Failures", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let tgt = b.node("Customer Endpoints", "HTTPS POST 2xx", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), emerald, s3);
            let dlq = b.node("Failed DLQ", "Retry Exhausted", C3_W2, R1, NW, NH, ShapeKind::Queue, Some(SymbolIcon::MessageQueue), red, s3);

            b.edge(api, q, "Enqueue", purple, EdgeArrowStyle::OneWay);
            b.edge(q, w, "Dequeue", indigo, EdgeArrowStyle::OneWay);
            b.edge(w, tgt, "Signed POST", emerald, EdgeArrowStyle::OneWay);
            b.edge(w, dlq, "Max Retries", red, EdgeArrowStyle::OneWay);
        }
        // --- Databases & Deployment ---
        ("db-sharding", "read-replicas") => {
            let s1 = b.section("1. App Layer", X1, TOP_Y, W1, H2, blue);
            let app = b.node("App Services", "R/W Connection Pool", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(app, pri);

            let s2 = b.section("2. Primary Write DB", X2, TOP_Y, W1, H2, indigo);
            let p_db = b.node("Primary DB", "All Writes (ACID)", C2A, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), indigo, s2);
            let proxy = b.node("Read Pool Proxy", "PgBouncer / ProxySQL", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), emerald, s2);

            let s3 = b.section("3. Read Replicas", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let rep = b.node("Read Replicas", "Scaled SELECTs", C3_W1, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(rep, wrk);

            b.edge(app, p_db, "Writes", indigo, EdgeArrowStyle::OneWay);
            b.edge(app, proxy, "Reads", emerald, EdgeArrowStyle::OneWay);
            b.edge(p_db, rep, "WAL Stream", purple, EdgeArrowStyle::OneWay);
            b.edge(proxy, rep, "Balanced Read", emerald, EdgeArrowStyle::TwoWay);
        }
        ("db-sharding", _) => {
            let s1 = b.section("1. App Layer", X1, TOP_Y, W1, H3, blue);
            let app = b.node("App Services", "Shard Key Queries", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);
            b.set_instances(app, pri);

            let s2 = b.section("2. Shard Router", X2, TOP_Y, W1, H3, indigo);
            let rtr = b.node("Shard Router", "Consistent Hash Map", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Router), indigo, s2);

            let s3 = b.section("3. Horizontal DB Shards", X3_AFTER_W1, TOP_Y, W1, H3, emerald);
            let sh1 = b.node("Shard 1 (A-H)", "Primary + Replica", C3_W1, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            let sh2 = b.node("Shard 2 (I-P)", "Primary + Replica", C3_W1, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            let sh3 = b.node("Shard 3 (Q-Z)", "Primary + Replica", C3_W1, R2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);
            b.set_instances(sh1, ctl);
            b.set_instances(sh2, ctl);
            b.set_instances(sh3, ctl);

            b.edge(app, rtr, "Query + Key", blue, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sh1, "Hash 0", emerald, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sh2, "Hash 1", emerald, EdgeArrowStyle::TwoWay);
            b.edge(rtr, sh3, "Hash 2", emerald, EdgeArrowStyle::TwoWay);
        }
        ("deployment-strategy", "canary-rollout") => {
            let s1 = b.section("1. Traffic Router", X1, TOP_Y, W1, H2, blue);
            let lb = b.node("Ingress / Mesh", "Weighted Split", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), blue, s1);
            b.set_instances(lb, ctl);

            let s2 = b.section("2. Canary Rings", X2, TOP_Y, W1, H2, indigo);
            let st = b.node("Stable v1.4", "90% Production", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), blue, s2);
            let cn = b.node("Canary v1.5", "10% New Release", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Kubernetes), amber, s2);
            b.set_instances(st, pri);
            b.set_instances(cn, wrk);

            let s3 = b.section("3. Automated Gate", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let mon = b.node("Metrics & Rollback", "SLO Error Budget", C3_W1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Prometheus), emerald, s3);

            b.edge(lb, st, "90% Traffic", blue, EdgeArrowStyle::OneWay);
            b.edge(lb, cn, "10% Canary", amber, EdgeArrowStyle::OneWay);
            b.edge(st, mon, "Baseline", blue, EdgeArrowStyle::OneWay);
            b.edge(cn, mon, "Error Rate", amber, EdgeArrowStyle::OneWay);
        }
        ("deployment-strategy", _) => {
            let s1 = b.section("1. Load Balancer", X1, TOP_Y, W1, H2, blue);
            let lb = b.node("Edge Load Balancer", "Instant Target Switch", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), blue, s1);
            b.set_instances(lb, ctl);

            let s2 = b.section("2. Blue / Green Environments", X2, TOP_Y, W1, H2, indigo);
            let blu = b.node("Blue Env (Live)", "v1.4 Serving 100%", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), blue, s2);
            let grn = b.node("Green Env (New)", "v1.5 Smoke Tested", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), emerald, s2);
            b.set_instances(blu, pri);
            b.set_instances(grn, wrk);

            let s3 = b.section("3. Shared Data Tier", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let db = b.node("Backward-Compat DB", "Zero-Downtime Schema", C3_W1, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s3);

            b.edge(lb, blu, "Active 100%", blue, EdgeArrowStyle::OneWay);
            b.edge(lb, grn, "Cutover / Undo", emerald, EdgeArrowStyle::OneWay);
            b.edge(blu, db, "SQL", blue, EdgeArrowStyle::TwoWay);
            b.edge(grn, db, "SQL", emerald, EdgeArrowStyle::TwoWay);
        }
        // --- Network & Security Architectures ---
        ("net-vpc-subnets", "hub-spoke-tgw") => {
            let s1 = b.section("1. Ingress / Egress Spoke", X1, TOP_Y, W1, H3, amber);
            let dmz = b.node("Inspection / DMZ VPC", "Firewall + NAT GW", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), amber, s1);

            let s2 = b.section("2. Transit Hub", X2, TOP_Y, W1, H3, indigo);
            let tgw = b.node("Transit Gateway", "Central Route Tables", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsTransitGateway), indigo, s2);
            b.set_instances(tgw, ctl);

            let s3 = b.section("3. Isolated Spoke VPCs", X3_AFTER_W1, TOP_Y, W1, H3, blue);
            let sp1 = b.node("Prod App VPC", "10.10.0.0/16", C3_W1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsVpc), emerald, s3);
            let sp2 = b.node("Shared Services VPC", "DNS / CI / Auth", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsVpc), blue, s3);
            let sp3 = b.node("Data / ML VPC", "10.30.0.0/16", C3_W1, R2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsVpc), purple, s3);
            b.set_instances(sp1, pri);
            b.set_instances(sp3, wrk);

            b.edge(dmz, tgw, "Inspected", amber, EdgeArrowStyle::TwoWay);
            b.edge(tgw, sp1, "Attachment", emerald, EdgeArrowStyle::TwoWay);
            b.edge(tgw, sp2, "Attachment", blue, EdgeArrowStyle::TwoWay);
            b.edge(tgw, sp3, "Attachment", purple, EdgeArrowStyle::TwoWay);
        }
        ("net-vpc-subnets", _) => {
            let s1 = b.section("1. Public Subnet (DMZ)", X1, TOP_Y, W1, H2, amber);
            let alb = b.node("Public ALB", "HTTPS Termination", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsElb), amber, s1);
            let nat = b.node("NAT Gateway", "Outbound Egress", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsNatGateway), slate, s1);
            b.set_instances(nat, ctl);

            let s2 = b.section("2. Private App Subnet", X2, TOP_Y, W1, H2, blue);
            let app = b.node("Private App Nodes", "No Public IP (10.0.1/24)", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsEc2), blue, s2);
            b.set_instances(app, pri);

            let s3 = b.section("3. Isolated Data Subnet", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let db = b.node("Isolated RDS DB", "No Internet Route", C3_W1, RM2, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::AwsRds), emerald, s3);
            b.set_instances(db, wrk);

            b.edge(alb, app, "Inbound", amber, EdgeArrowStyle::OneWay);
            b.edge(app, nat, "Egress", slate, EdgeArrowStyle::OneWay);
            b.edge(app, db, "Private SQL", emerald, EdgeArrowStyle::TwoWay);
        }
        ("net-hybrid-vpn", "zero-trust-ztna") => {
            let s1 = b.section("1. Remote Workforce", X1, TOP_Y, W1, H2, blue);
            let usr = b.node("Managed Devices", "Device Posture + MFA", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Users), blue, s1);

            let s2 = b.section("2. Zero-Trust Broker (ZTNA)", X2, TOP_Y, W2, H2, indigo);
            let zt = b.node("ZTNA Policy Edge", "Identity & Per-App Auth", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Lock), indigo, s2);
            let con = b.node("Private Connectors", "Outbound-Only Tunnel", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Vpn), emerald, s2);
            b.set_instances(con, pri);

            let s3 = b.section("3. Private Apps", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let app = b.node("Internal Apps & SSH", "Zero Open Inbound Ports", C3_W2, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), emerald, s3);
            b.set_instances(app, wrk);

            b.edge(usr, zt, "mTLS + OIDC", blue, EdgeArrowStyle::TwoWay);
            b.edge(zt, con, "Encrypted", indigo, EdgeArrowStyle::TwoWay);
            b.edge(con, app, "App Access", emerald, EdgeArrowStyle::TwoWay);
        }
        ("net-hybrid-vpn", _) => {
            let s1 = b.section("1. On-Premises DC", X1, TOP_Y, W1, H2, slate);
            let dc = b.node("Customer Router", "BGP ASN / Core LAN", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Router), slate, s1);
            b.set_instances(dc, ctl);

            let s2 = b.section("2. Hybrid Connectivity", X2, TOP_Y, W1, H2, indigo);
            let dx = b.node("Direct Connect", "Private 10G Fiber", C2A, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsDirectConnect), indigo, s2);
            let vpn = b.node("Site-to-Site VPN", "IPSec Backup Tunnel", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Vpn), amber, s2);
            b.set_instances(vpn, pri);

            let s3 = b.section("3. Cloud VPC", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let vpc = b.node("Cloud VPC Apps", "Private Endpoints", C3_W1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::AwsVpc), emerald, s3);
            b.set_instances(vpc, wrk);

            b.edge(dc, dx, "Primary BGP", indigo, EdgeArrowStyle::TwoWay);
            b.edge(dc, vpn, "Backup IPSec", amber, EdgeArrowStyle::TwoWay);
            b.edge(dx, vpc, "Private VIF", indigo, EdgeArrowStyle::TwoWay);
            b.edge(vpn, vpc, "Failover", amber, EdgeArrowStyle::TwoWay);
        }
        ("net-dmz-waf", _) => {
            let s1 = b.section("1. Perimeter Defense", X1, TOP_Y, W1, H2, red);
            let waf = b.node("Edge DDoS + WAF", "OWASP + Bot Mitigation", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), red, s1);
            b.set_instances(waf, pri);

            let s2 = b.section("2. DMZ & Internal Firewall", X2, TOP_Y, W2, H2, amber);
            let dmz = b.node("DMZ Reverse Proxy", "TLS Offload (NGINX)", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Nginx), amber, s2);
            let fw = b.node("Internal Firewall", "L4/L7 Deep Inspection", C2B, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), red, s2);
            b.set_instances(fw, ctl);

            let s3 = b.section("3. Trusted Core LAN", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let core = b.node("Core App & DB Zone", "Restricted VLAN", C3_W2, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), emerald, s3);
            b.set_instances(core, wrk);

            b.edge(waf, dmz, "Filtered HTTP", red, EdgeArrowStyle::OneWay);
            b.edge(dmz, fw, "Proxy Pass", amber, EdgeArrowStyle::OneWay);
            b.edge(fw, core, "Allowed VLAN", emerald, EdgeArrowStyle::TwoWay);
        }
        ("net-cdn-lb", _) => {
            let s1 = b.section("1. DNS & Edge CDN", X1, TOP_Y, W1, H2, blue);
            let dns = b.node("Anycast DNS", "Route53 / Cloudflare", C1, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Dns), blue, s1);
            let cdn = b.node("Global CDN PoPs", "Edge Cache + TLS 1.3", C1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Cdn), indigo, s1);
            b.set_instances(cdn, pri);

            let s2 = b.section("2. L7 Load Balancing", X2, TOP_Y, W1, H2, indigo);
            let lb = b.node("L7 Load Balancer", "Health Check + Sticky", C2A, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), indigo, s2);
            b.set_instances(lb, ctl);

            let s3 = b.section("3. Origin Pool", X3_AFTER_W1, TOP_Y, W1, H2, emerald);
            let orig = b.node("Origin Servers", "Auto-Scaled Web/API", C3_W1, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), emerald, s3);
            b.set_instances(orig, wrk);

            b.edge(dns, cdn, "Resolve PoP", blue, EdgeArrowStyle::OneWay);
            b.edge(cdn, lb, "Cache Miss", indigo, EdgeArrowStyle::OneWay);
            b.edge(lb, orig, "Balanced", emerald, EdgeArrowStyle::TwoWay);
        }
        // --- Cybersecurity Threat Modeling & Defense Patterns ---
        ("sec-threat-web-owasp", "ssrf-imds-defense") => {
            let s1 = b.section("1. Threat Vector (SSRF)", X1, TOP_Y, W1, H2, red);
            let att = b.node("Untrusted URL Input", "Internal IP / Metadata?", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), red, s1);

            let s2 = b.section("2. Validator & Egress Proxy", X2, TOP_Y, W2, H2, amber);
            let val = b.node("URL Allowlist Guard", "HTTPS Only + DNS Pin", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), amber, s2);
            let egp = b.node("Egress Firewall", "Deny RFC1918 & 169.254", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), indigo, s2);
            let blk = b.node("Blocked + SIEM Alert", "403 Forbidden Log", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s2);
            b.set_instances(val, pri);
            b.set_instances(egp, ctl);

            let s3 = b.section("3. Protected Targets", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let ext = b.node("Approved External API", "Allowlisted Host", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), emerald, s3);
            let imds = b.node("Cloud IMDSv2", "Hop-Limit=1 (Isolated)", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Storage), slate, s3);
            b.set_instances(ext, wrk);

            b.edge(att, val, "Webhook / Fetch URL", red, EdgeArrowStyle::OneWay);
            b.edge(val, egp, "Valid Host", indigo, EdgeArrowStyle::OneWay);
            b.edge(val, blk, "Internal IP Blocked", red, EdgeArrowStyle::OneWay);
            b.edge(egp, ext, "Safe Egress", emerald, EdgeArrowStyle::TwoWay);
            b.edge(blk, imds, "Protected", slate, EdgeArrowStyle::OneWay);
        }
        ("sec-threat-web-owasp", _) => {
            let s1 = b.section("1. Untrusted Web Traffic", X1, TOP_Y, W1, H2, red);
            let att = b.node("Malicious / User Req", "SQLi / XSS / CSRF Probe", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), red, s1);

            let s2 = b.section("2. Edge & App Defenses", X2, TOP_Y, W2, H2, amber);
            let waf = b.node("WAF + Strict CSP", "Block XSS / Signatures", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), amber, s2);
            let api = b.node("Hardened API", "Origin Guard + Prep SQL", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s2);
            let drp = b.node("Dropped + Alert", "403 WAF / CSRF Reject", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s2);
            b.set_instances(waf, pri);
            b.set_instances(api, ctl);

            let s3 = b.section("3. Least-Privilege Data", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("Database (App Role)", "Parameterized Queries", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(db, wrk);

            b.edge(att, waf, "HTTPS Req", red, EdgeArrowStyle::OneWay);
            b.edge(waf, api, "Clean + Valid Origin", indigo, EdgeArrowStyle::TwoWay);
            b.edge(waf, drp, "Blocked Attack", red, EdgeArrowStyle::OneWay);
            b.edge(api, db, "Bind Params Only", emerald, EdgeArrowStyle::TwoWay);
        }
        ("sec-ddos-bot-defense", "credential-stuffing") => {
            let s1 = b.section("1. Automated Login Wave", X1, TOP_Y, W1, H2, red);
            let bot = b.node("Credential Stuffing", "Leaked Password Lists", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), red, s1);

            let s2 = b.section("2. Bot & Risk Engine", X2, TOP_Y, W2, H2, amber);
            let rsk = b.node("Risk & Velocity Guard", "IP/Account Rate Limit", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), amber, s2);
            let mfa = b.node("MFA / Step-Up Gate", "WebAuthn / Passkey", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), indigo, s2);
            let blk = b.node("Tarpit / Lockout", "Block + SIEM Event", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s2);
            b.set_instances(rsk, pri);
            b.set_instances(mfa, ctl);

            let s3 = b.section("3. Identity Provider", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let idp = b.node("Auth / IdP Service", "Argon2id + Session", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(idp, wrk);

            b.edge(bot, rsk, "POST /login Flood", red, EdgeArrowStyle::OneWay);
            b.edge(rsk, mfa, "Challenge", indigo, EdgeArrowStyle::OneWay);
            b.edge(rsk, blk, "High Risk (429)", red, EdgeArrowStyle::OneWay);
            b.edge(mfa, idp, "Verified User", emerald, EdgeArrowStyle::TwoWay);
        }
        ("sec-ddos-bot-defense", _) => {
            let s1 = b.section("1. Volumetric Flood", X1, TOP_Y, W1, H2, red);
            let fld = b.node("DDoS Botnet + Users", "L3/L4 SYN + L7 Flood", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Globe), red, s1);

            let s2 = b.section("2. Anycast Scrubbing & WAF", X2, TOP_Y, W2, H2, amber);
            let scb = b.node("Anycast Edge Scrub", "SYN Cookies + Geo/ASN", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Cdn), amber, s2);
            let waf = b.node("L7 WAF + Rate Limit", "Token Bucket / Bot", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), indigo, s2);
            let sink = b.node("Blackhole / Drop", "99% Flood Absorbed", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s2);
            b.set_instances(scb, pri);
            b.set_instances(waf, ctl);

            let s3 = b.section("3. Protected Origin", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let org = b.node("Origin Auto-Scale", "Clean Traffic Only", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), emerald, s3);
            b.set_instances(org, wrk);

            b.edge(fld, scb, "Mixed Traffic", red, EdgeArrowStyle::OneWay);
            b.edge(scb, waf, "Scrubbed L7", indigo, EdgeArrowStyle::OneWay);
            b.edge(scb, sink, "Drop L3/L4 Flood", red, EdgeArrowStyle::OneWay);
            b.edge(waf, org, "Verified Requests", emerald, EdgeArrowStyle::TwoWay);
        }
        ("sec-lateral-movement", "short-lived-iam") => {
            let s1 = b.section("1. Workload Identity", X1, TOP_Y, W1, H2, blue);
            let wk = b.node("App Workload", "Zero Static Keys", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), blue, s1);

            let s2 = b.section("2. Ephemeral Token & Vault", X2, TOP_Y, W2, H2, purple);
            let oidc = b.node("OIDC / STS Broker", "15-min Short Token", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), purple, s2);
            let vlt = b.node("Secrets Manager", "Dynamic DB Lease", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), amber, s2);
            let aud = b.node("SIEM & Auto-Revoke", "Detect Anomaly -> Kill", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s2);
            b.set_instances(oidc, pri);
            b.set_instances(vlt, ctl);

            let s3 = b.section("3. Scoped Data Tier", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let db = b.node("Production DB", "Scoped Role + TTL", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(db, wrk);

            b.edge(wk, oidc, "Attest Identity", blue, EdgeArrowStyle::TwoWay);
            b.edge(oidc, vlt, "Issue Lease", amber, EdgeArrowStyle::TwoWay);
            b.edge(oidc, aud, "Audit Trail", red, EdgeArrowStyle::OneWay);
            b.edge(vlt, db, "Temp Creds (15m)", emerald, EdgeArrowStyle::TwoWay);
        }
        ("sec-lateral-movement", _) => {
            let s1 = b.section("1. Compromised Edge", X1, TOP_Y, W1, H2, red);
            let bad = b.node("Compromised Edge Pod", "East-West Pivot Attempt", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), red, s1);

            let s2 = b.section("2. Zero-Trust Mesh Policy", X2, TOP_Y, W2, H2, purple);
            let msh = b.node("SPIFFE mTLS Mesh", "Deny-by-Default Policy", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), purple, s2);
            let fal = b.node("Runtime Sensor", "Falco / eBPF Alert", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), amber, s2);
            let alw = b.node("Allowed Path Only", "Strict L7 RBAC", C2B, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::LoadBalancer), emerald, s2);
            b.set_instances(msh, pri);
            b.set_instances(fal, ctl);

            let s3 = b.section("3. Protected Core & SOC", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let core = b.node("Payment / Vault Core", "Unreachable (Contained)", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            let siem = b.node("SOC / SIEM", "Isolate Pod Auto-Action", C3_W2, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Monitor), red, s3);
            b.set_instances(core, wrk);

            b.edge(bad, msh, "Lateral Scan", red, EdgeArrowStyle::OneWay);
            b.edge(msh, alw, "mTLS Verified", emerald, EdgeArrowStyle::OneWay);
            b.edge(msh, fal, "Policy Denied!", amber, EdgeArrowStyle::OneWay);
            b.edge(alw, core, "Least Privilege", emerald, EdgeArrowStyle::TwoWay);
            b.edge(fal, siem, "Alert + Quarantine", red, EdgeArrowStyle::OneWay);
        }
        ("sec-supply-chain-ci", _) => {
            let s1 = b.section("1. Verified Source", X1, TOP_Y, W1, H2, blue);
            let git = b.node("Signed Git Commit", "GPG + 2-Person Review", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::User), blue, s1);

            let s2 = b.section("2. Ephemeral SLSA Build", X2, TOP_Y, W2, H2, indigo);
            let ci = b.node("Isolated CI Runner", "SAST + Lockfile + SBOM", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), indigo, s2);
            let sgn = b.node("Cosign + Registry", "Sign Image Digest", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s2);
            let scn = b.node("CVE / Secret Scanner", "Fail Build on High CVE", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), red, s2);
            b.set_instances(ci, pri);
            b.set_instances(sgn, ctl);

            let s3 = b.section("3. Cluster Admission Gate", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let adm = b.node("Kyverno / OPA Gate", "Verify Cosign Signature", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Firewall), emerald, s3);
            b.set_instances(adm, wrk);

            b.edge(git, ci, "Signed PR", blue, EdgeArrowStyle::OneWay);
            b.edge(ci, sgn, "Attest + Sign", emerald, EdgeArrowStyle::OneWay);
            b.edge(ci, scn, "Scan Deps/Secrets", red, EdgeArrowStyle::OneWay);
            b.edge(sgn, adm, "Deploy Verified", emerald, EdgeArrowStyle::OneWay);
        }
        // --- High-Scale System Design ---
        ("sysdesign-high-scale", "social-feed") => {
            let s1 = b.section("1. Client & API", X1, TOP_Y, W1, H2, blue);
            let gw = b.node("API Gateway", "Post & Timeline API", C1, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Api), blue, s1);
            b.set_instances(gw, pri);

            let s2 = b.section("2. Fanout & Timeline Cache", X2, TOP_Y, W2, H2, purple);
            let fan = b.node("Fanout Workers", "Push to Followers", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), purple, s2);
            let cache = b.node("Redis Feed Cache", "Precomputed Timelines", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            let graph = b.node("Social Graph DB", "Followers & Posts", C2B, R1, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Postgres), emerald, s2);
            b.set_instances(fan, wrk);
            b.set_instances(cache, ctl);

            let s3 = b.section("3. Media CDN", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let cdn = b.node("Media CDN + S3", "Images & Video", C3_W2, R0, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Cdn), emerald, s3);

            b.edge(gw, fan, "New Post", blue, EdgeArrowStyle::OneWay);
            b.edge(fan, cache, "Fanout Feed", red, EdgeArrowStyle::OneWay);
            b.edge(fan, graph, "Lookup Graph", emerald, EdgeArrowStyle::TwoWay);
            b.edge(cache, cdn, "Media URLs", emerald, EdgeArrowStyle::OneWay);
        }
        ("sysdesign-high-scale", _) => {
            let s1 = b.section("1. Chat Clients", X1, TOP_Y, W1, H2, blue);
            let cli = b.node("Mobile / Web Chat", "Persistent WebSocket", C1, RM2, NW, NH, ShapeKind::MobileScreen, Some(SymbolIcon::MobileApp), blue, s1);

            let s2 = b.section("2. Realtime Chat Tier", X2, TOP_Y, W2, H2, purple);
            let wsg = b.node("WebSocket Gateway", "Stateful Connections", C2A, RM2, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::ServerNode), purple, s2);
            let pubsub = b.node("Redis PubSub", "Presence & Fanout", C2B, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Redis), red, s2);
            let push = b.node("Push Notifier", "APNs / FCM Offline", C2B, R1, NW, NH, ShapeKind::ReactFlowCard, Some(SymbolIcon::Microservice), amber, s2);
            b.set_instances(wsg, pri);
            b.set_instances(pubsub, ctl);

            let s3 = b.section("3. Durable Messages", X3_AFTER_W2, TOP_Y, W1, H2, emerald);
            let store = b.node("Message Store", "Cassandra / ScyllaDB", C3_W2, R0, NW, NH, ShapeKind::Cylinder, Some(SymbolIcon::Storage), emerald, s3);
            b.set_instances(store, wrk);

            b.edge(cli, wsg, "WSS", blue, EdgeArrowStyle::TwoWay);
            b.edge(wsg, pubsub, "Broadcast", red, EdgeArrowStyle::TwoWay);
            b.edge(wsg, push, "Offline User", amber, EdgeArrowStyle::OneWay);
            b.edge(pubsub, store, "Persist", emerald, EdgeArrowStyle::OneWay);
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
