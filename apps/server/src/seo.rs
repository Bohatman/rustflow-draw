use axum::{
    extract::Path,
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
};

#[derive(Clone, Copy)]
pub struct SeoVariant {
    pub id: &'static str,
    pub label: &'static str,
    pub note: &'static str,
}

#[derive(Clone, Copy)]
pub struct SeoTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub vendor: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub variants: &'static [SeoVariant],
}

pub const SEO_TEMPLATES: &[SeoTemplate] = &[
    SeoTemplate {
        id: "apache-kafka",
        name: "Apache Kafka Architecture Diagram",
        vendor: "Apache Open Source",
        category: "Kafka & Streaming",
        summary: "Event streaming cluster with producers, brokers, schema registry, connectors, and consumer groups — compare KRaft 3.7+/4.0 vs legacy ZooKeeper.",
        variants: &[
            SeoVariant { id: "kraft", label: "Kafka 3.7+ / 4.0 (KRaft - No ZooKeeper)", note: "Built-in KRaft Controller Quorum inside the Kafka cluster (ZooKeeper removed)." },
            SeoVariant { id: "zookeeper", label: "Kafka 2.x / 3.x (Legacy ZooKeeper)", note: "External ZooKeeper ensemble for broker metadata & leader election." },
        ],
    },
    SeoTemplate {
        id: "confluent-kafka",
        name: "Confluent Kafka Architecture Diagram",
        vendor: "Confluent",
        category: "Kafka & Streaming",
        summary: "Enterprise event streaming with Schema Registry, Flink SQL / ksqlDB, and managed connectors — Confluent Cloud Kora vs Self-Managed Platform.",
        variants: &[
            SeoVariant { id: "cloud", label: "Confluent Cloud (Serverless Kora)", note: "Serverless Kora engine, Confluent Cloud Flink SQL, and Fully Managed Connectors." },
            SeoVariant { id: "platform", label: "Confluent Platform (Self-Managed)", note: "Self-hosted KRaft Brokers with Control Center, ksqlDB, and Schema Registry." },
        ],
    },
    SeoTemplate {
        id: "redhat-amq-streams",
        name: "Red Hat Streams for Apache Kafka (Strimzi / OpenShift)",
        vendor: "Red Hat / Strimzi",
        category: "Kafka & Streaming",
        summary: "Kubernetes-native Kafka on OpenShift managed by the Strimzi Cluster Operator — KRaft NodePools + Cruise Control vs AMQ Streams 2.x ZooKeeper.",
        variants: &[
            SeoVariant { id: "kraft-openshift", label: "Streams 2.7+ (KRaft NodePools + Cruise Control)", note: "KafkaNodePool CRDs in KRaft mode, Cruise Control rebalancing, and MirrorMaker 2." },
            SeoVariant { id: "zk-openshift", label: "AMQ Streams 2.x (ZooKeeper StatefulSet)", note: "OpenShift operator with separate ZooKeeper StatefulSet & Entity Operator." },
        ],
    },
    SeoTemplate {
        id: "aws-msk",
        name: "AWS MSK (Managed Streaming for Apache Kafka) Architecture",
        vendor: "AWS",
        category: "Kafka & Streaming",
        summary: "Amazon MSK integrated with AWS Glue Schema Registry, Managed Flink, MSK Connect, Lambda, and S3 Data Lake.",
        variants: &[
            SeoVariant { id: "provisioned-kraft", label: "MSK Provisioned (KRaft 3.7+)", note: "Multi-AZ KRaft brokers in AWS VPC with Glue Schema Registry, MSK Connect & Flink." },
            SeoVariant { id: "serverless", label: "MSK Serverless (Auto-Scaling)", note: "Zero broker management with automatic partition scaling, IAM auth, and Lambda." },
            SeoVariant { id: "provisioned-zk", label: "MSK Provisioned (Legacy ZooKeeper)", note: "Classic Provisioned MSK cluster with AWS-managed ZooKeeper and MSK Connect." },
        ],
    },
    SeoTemplate {
        id: "azure-eventhubs-kafka",
        name: "Azure Event Hubs (Kafka API) Architecture",
        vendor: "Microsoft Azure",
        category: "Kafka & Streaming",
        summary: "Kafka-compatible event ingestion on Azure Event Hubs with Auto Capture to Data Lake Gen2, Azure Functions, and Cosmos DB.",
        variants: &[
            SeoVariant { id: "premium", label: "Event Hubs Premium / Dedicated", note: "Dedicated Kafka endpoint with Schema Registry, Capture to Data Lake, and Functions." },
        ],
    },
    SeoTemplate {
        id: "rabbitmq-amqp",
        name: "RabbitMQ / AMQP Exchange Architecture",
        vendor: "RabbitMQ",
        category: "Kafka & Streaming",
        summary: "Flexible AMQP message routing with Topic & Fanout exchanges, worker pools, and Dead-Letter Queue (DLQ).",
        variants: &[
            SeoVariant { id: "topic-dlq", label: "Topic Exchange + DLQ", note: "Routing keys direct messages to worker queues with automatic Dead-Letter Queue." },
            SeoVariant { id: "fanout-pubsub", label: "Fanout PubSub", note: "Broadcasts every published message simultaneously to all bound subscriber queues." },
        ],
    },
    SeoTemplate {
        id: "k8s-production",
        name: "Kubernetes Production Cluster Architecture",
        vendor: "CNCF / Kubernetes",
        category: "Cloud & Tech",
        summary: "Production Kubernetes traffic routing and workload scaling — compare K8s 1.30+ Gateway API vs classic Ingress NGINX.",
        variants: &[
            SeoVariant { id: "gateway-api", label: "K8s 1.30+ (Gateway API + HTTPRoute)", note: "Modern Gateway API controller with HTTPRoute canary splitting to Deployment Pods." },
            SeoVariant { id: "ingress-nginx", label: "K8s Classic (Ingress NGINX)", note: "Classic Ingress NGINX controller routing to ClusterIP Services and StatefulSet DB." },
        ],
    },
    SeoTemplate {
        id: "cloud-microservices",
        name: "Cloud Microservices & API Gateway Architecture",
        vendor: "Multi-Cloud",
        category: "Cloud & Tech",
        summary: "Production API Gateway routing traffic to scalable microservices, cache, event bus, and database.",
        variants: &[
            SeoVariant { id: "event-driven", label: "Event-Driven (API GW + Kafka)", note: "API Gateway routes requests to services publishing async events via Kafka." },
            SeoVariant { id: "sync-rest", label: "Synchronous REST / gRPC", note: "Direct API Gateway -> Services -> Redis Cache + PostgreSQL." },
        ],
    },
    SeoTemplate {
        id: "redis-caching",
        name: "Redis HA & Caching Architecture",
        vendor: "Redis",
        category: "Cloud & Tech",
        summary: "Low-latency Cache-Aside tier protecting PostgreSQL — compare Redis Cluster Shards vs Redis Sentinel HA.",
        variants: &[
            SeoVariant { id: "redis-cluster", label: "Redis Cluster (Sharded)", note: "16384 hash-slot sharded Redis Cluster with automatic failover and S3 RDB backups." },
            SeoVariant { id: "redis-sentinel", label: "Redis Sentinel (HA Quorum)", note: "3-node Sentinel quorum monitoring Redis Primary & Replicas for automatic promotion." },
        ],
    },
    SeoTemplate {
        id: "oauth-oidc-auth",
        name: "OAuth 2.1 / OIDC Zero-Trust Authentication",
        vendor: "IETF / Keycloak",
        category: "Cloud & Tech",
        summary: "Industry-standard identity federation with PKCE + JWKS API Gateway validation or BFF HttpOnly cookie proxy.",
        variants: &[
            SeoVariant { id: "oidc-pkce", label: "OAuth 2.1 + OIDC (PKCE + JWT)", note: "Client authenticates via IdP; API Gateway verifies Bearer JWT against JWKS." },
            SeoVariant { id: "bff-pattern", label: "BFF (Backend-for-Frontend Cookie Proxy)", note: "Browser uses HttpOnly session cookie; BFF holds OAuth tokens server-side." },
        ],
    },
    SeoTemplate {
        id: "multi-region-dr",
        name: "Multi-Region Active-Active & Disaster Recovery",
        vendor: "Multi-Cloud HA",
        category: "Cloud & Tech",
        summary: "Geo-distributed high availability with global DNS routing and cross-region database replication.",
        variants: &[
            SeoVariant { id: "active-active", label: "Active-Active + Global DB", note: "Geo-routed traffic hits Region A and Region B concurrently with global DB." },
            SeoVariant { id: "active-passive", label: "Primary + Warm Standby DR", note: "Primary serves 100% traffic while async replication keeps DR region ready." },
        ],
    },
    SeoTemplate {
        id: "aws-serverless",
        name: "AWS Serverless Event-Driven Architecture",
        vendor: "AWS",
        category: "Cloud & Tech",
        summary: "Zero-server AWS application with CloudFront, API Gateway, Lambda, EventBridge/SQS, and DynamoDB.",
        variants: &[
            SeoVariant { id: "event-driven", label: "EventBridge / SQS Async Workers", note: "Decoupled async Lambda workers triggered by EventBridge/SQS writing to DynamoDB." },
            SeoVariant { id: "rest-lambda", label: "Synchronous REST Lambda", note: "CloudFront -> API Gateway -> Lambda -> DynamoDB + S3." },
        ],
    },
    SeoTemplate {
        id: "service-mesh",
        name: "Zero-Trust Service Mesh (Istio & Envoy mTLS)",
        vendor: "CNCF / Istio",
        category: "Cloud & Tech",
        summary: "Automatic mutual TLS encryption, xDS traffic policies, and mesh observability via Envoy sidecar proxies.",
        variants: &[
            SeoVariant { id: "istio-mtls", label: "Istio Control Plane + Envoy Sidecars", note: "Istiod distributes mTLS certs; Envoy sidecars secure all east-west pod traffic." },
        ],
    },
    SeoTemplate {
        id: "net-vpc-subnets",
        name: "Enterprise VPC & Subnet Network Topology",
        vendor: "Network / Cloud",
        category: "Network & Security",
        summary: "Segmented cloud network with Public DMZ, Private App, and Isolated Data subnets or Hub-and-Spoke Transit Gateway.",
        variants: &[
            SeoVariant { id: "aws-3tier-vpc", label: "3-Tier VPC (Public / Private / Isolated)", note: "Only ALB & NAT sit in Public Subnet; App & RDS DB remain strictly private." },
            SeoVariant { id: "hub-spoke-tgw", label: "Hub & Spoke Transit Gateway", note: "Central Transit Gateway inspects & routes east-west traffic between Spoke VPCs." },
        ],
    },
    SeoTemplate {
        id: "net-hybrid-vpn",
        name: "Hybrid Cloud VPN, Direct Connect & ZTNA",
        vendor: "Enterprise Network",
        category: "Network & Security",
        summary: "Private connectivity linking on-premises data centers or remote workforce to cloud VPCs.",
        variants: &[
            SeoVariant { id: "direct-connect", label: "Direct Connect + IPSec VPN HA", note: "Dedicated private 10G fiber with automatic BGP failover over IPSec VPN." },
            SeoVariant { id: "zero-trust-ztna", label: "Zero-Trust Network Access (ZTNA)", note: "Identity-aware per-app Zero-Trust tunnels replacing legacy full-network VPNs." },
        ],
    },
    SeoTemplate {
        id: "net-dmz-waf",
        name: "DMZ, WAF & Edge Perimeter Security Architecture",
        vendor: "Network Security",
        category: "Network & Security",
        summary: "Defense-in-depth perimeter with Edge DDoS/WAF, DMZ reverse proxy, internal firewall, and trusted core VLAN.",
        variants: &[
            SeoVariant { id: "edge-waf-dmz", label: "Dual-Firewall Perimeter DMZ", note: "Terminates TLS & inspects HTTP in DMZ before allowing traffic into Core LAN." },
        ],
    },
    SeoTemplate {
        id: "net-cdn-lb",
        name: "Global CDN, Anycast DNS & L7 Load Balancing",
        vendor: "Edge Network",
        category: "Network & Security",
        summary: "Low-latency global content delivery combining Anycast DNS, Edge CDN PoPs, and L7 origin load balancing.",
        variants: &[
            SeoVariant { id: "global-anycast", label: "Anycast DNS -> CDN -> L7 LB -> Origins", note: "Serves cached content from nearest Edge PoP and load-balances dynamic origins." },
        ],
    },
    SeoTemplate {
        id: "pattern-cqrs",
        name: "CQRS & Event Sourcing Architecture Pattern",
        vendor: "Design Pattern",
        category: "Design Patterns",
        summary: "Separate write (Command) and read (Query) models with an append-only Event Store or Read Replica split.",
        variants: &[
            SeoVariant { id: "cqrs-es", label: "CQRS + Event Store + Projector", note: "Commands append to Event Store; Projector builds denormalized Read Views." },
            SeoVariant { id: "cqrs-simple", label: "CQRS (Primary Write + Read Replica)", note: "Command Service writes to Primary DB; async replication feeds Read Replicas." },
        ],
    },
    SeoTemplate {
        id: "pattern-saga",
        name: "Saga Pattern (Distributed Transactions)",
        vendor: "Design Pattern",
        category: "Design Patterns",
        summary: "Coordinate multi-service transactions with compensating rollbacks — compare Orchestration vs Choreography.",
        variants: &[
            SeoVariant { id: "orchestration", label: "Saga Orchestration (Temporal / Step Fn)", note: "Central coordinator invokes Payment, Inventory, and Shipping with rollbacks." },
            SeoVariant { id: "choreography", label: "Event-Driven Choreography", note: "Decentralized services react to domain events on Kafka and emit compensations." },
        ],
    },
    SeoTemplate {
        id: "pattern-outbox-cdc",
        name: "Transactional Outbox & Debezium CDC Pattern",
        vendor: "Design Pattern",
        category: "Design Patterns",
        summary: "Guarantee atomic database write + event publish without dual-write inconsistencies.",
        variants: &[
            SeoVariant { id: "debezium-cdc", label: "Outbox Table + Debezium WAL CDC", note: "Single ACID tx writes domain + outbox; Debezium tails DB WAL into Kafka." },
            SeoVariant { id: "polling-relay", label: "Outbox Table + Polling Relay Worker", note: "Background relay polls unpublished outbox rows and publishes to broker." },
        ],
    },
    SeoTemplate {
        id: "pattern-strangler",
        name: "Strangler Fig Legacy Migration Pattern",
        vendor: "Design Pattern",
        category: "Design Patterns",
        summary: "Incrementally migrate a legacy monolith to modern microservices behind a zero-downtime routing facade.",
        variants: &[
            SeoVariant { id: "api-facade", label: "Strangler Routing Facade", note: "Sends migrated paths to Modern Service/DB and legacy paths to Monolith/DB." },
        ],
    },
    SeoTemplate {
        id: "pattern-circuit-breaker",
        name: "Edge Resilience: Rate Limiter, Circuit Breaker & DLQ",
        vendor: "Design Pattern",
        category: "Design Patterns",
        summary: "Protect downstream services from cascading failures with Rate Limiting, Circuit Breaker, Fallback Cache, and DLQ.",
        variants: &[
            SeoVariant { id: "resilient-edge", label: "Rate Limiter -> Circuit Breaker -> Fallback/DLQ", note: "Trips circuit on failures to serve fallback or route failed messages to DLQ." },
        ],
    },
    SeoTemplate {
        id: "graphql-federation",
        name: "GraphQL Federation (Supergraph) Architecture",
        vendor: "Apollo / GraphQL",
        category: "Design Patterns",
        summary: "Unified Supergraph Router composing distributed Users, Orders, and Products domain Subgraphs.",
        variants: &[
            SeoVariant { id: "supergraph", label: "Apollo Router -> Domain Subgraphs", note: "Clients send one GraphQL query; Router plans & fans out across subgraphs." },
        ],
    },
    SeoTemplate {
        id: "webhook-delivery",
        name: "Webhook Delivery & Exponential Backoff Retry Pipeline",
        vendor: "System Design",
        category: "Design Patterns",
        summary: "Reliable outbound HMAC-signed webhook delivery with FIFO queue buffering, retries, and DLQ.",
        variants: &[
            SeoVariant { id: "retry-dlq", label: "API -> Queue -> Workers -> Targets / DLQ", note: "Signs payloads with HMAC, retries with backoff, and isolates failures in DLQ." },
        ],
    },
    SeoTemplate {
        id: "db-sharding",
        name: "Database Sharding & Read Replicas Architecture",
        vendor: "System Design",
        category: "Design Patterns",
        summary: "Horizontal database scaling via consistent-hash shard routing or read-replica pool distribution.",
        variants: &[
            SeoVariant { id: "hash-shards", label: "Consistent-Hash Horizontal Shards", note: "Shard Router distributes queries evenly across independent Primary+Replica shards." },
            SeoVariant { id: "read-replicas", label: "Primary Write DB + Read Replicas", note: "Writes hit Primary DB; PgBouncer/ProxySQL balances reads across replicas." },
        ],
    },
    SeoTemplate {
        id: "sysdesign-high-scale",
        name: "High-Scale System Design (Realtime Chat & Social Feed)",
        vendor: "System Design",
        category: "Design Patterns",
        summary: "Classic distributed system designs for stateful WebSocket chat and fan-out-on-write social timelines.",
        variants: &[
            SeoVariant { id: "realtime-chat", label: "Realtime WebSocket Chat", note: "Stateful WebSocket gateways coordinate via Redis PubSub & durable Message Store." },
            SeoVariant { id: "social-feed", label: "Social Feed (Fanout-on-Write)", note: "New posts fan out asynchronously into followers' precomputed Redis feed caches." },
        ],
    },
    SeoTemplate {
        id: "ai-rag-pipeline",
        name: "Enterprise AI / RAG Agent Architecture",
        vendor: "AWS Bedrock / Azure OpenAI",
        category: "AI & Data",
        summary: "Retrieval-Augmented Generation pipeline with Vector Search, Knowledge Base, and LLM Orchestrator.",
        variants: &[
            SeoVariant { id: "aws-bedrock", label: "AWS Bedrock + Vector Store + S3", note: "User App -> Agent Orchestrator -> Amazon Bedrock + Vector Store + S3." },
            SeoVariant { id: "azure-openai", label: "Azure OpenAI + Azure AI Search", note: "Enterprise User -> AI Orchestrator -> Azure OpenAI + AI Search + Blob." },
        ],
    },
    SeoTemplate {
        id: "lakehouse-medallion",
        name: "Medallion Lakehouse (Bronze / Silver / Gold)",
        vendor: "Databricks / Iceberg / Spark",
        category: "AI & Data",
        summary: "Layered lakehouse refining raw data through Bronze, Silver, and Gold tables for BI and ML.",
        variants: &[
            SeoVariant { id: "delta-iceberg", label: "Batch Spark + Delta / Iceberg", note: "Ingests raw data into Bronze, cleans into Silver, aggregates Gold marts." },
            SeoVariant { id: "streaming-lakehouse", label: "Streaming Kafka + Flink + Iceberg", note: "Real-time Kafka ingestion processed by Flink directly into Iceberg tables." },
        ],
    },
    SeoTemplate {
        id: "modern-data-stack",
        name: "Modern Data Stack (ELT + dbt + Snowflake / Airflow)",
        vendor: "Snowflake / dbt / Airflow",
        category: "AI & Data",
        summary: "Cloud ELT pipeline with automated connectors, dbt SQL transformations, or Apache Airflow DAGs.",
        variants: &[
            SeoVariant { id: "dbt-warehouse", label: "Fivetran/Airbyte -> Snowflake + dbt -> BI", note: "Connectors land raw tables; dbt transforms into governed models for BI." },
            SeoVariant { id: "airflow-etl", label: "Apache Airflow Orchestrated Warehouse", note: "Airflow schedules DAGs across Data Lake, Cloud Warehouse, and ML Feature Store." },
        ],
    },
    SeoTemplate {
        id: "observability-otel",
        name: "Observability Stack (OpenTelemetry LGTM & Elastic ELK)",
        vendor: "CNCF / Grafana / Elastic",
        category: "DevOps & Obs",
        summary: "Unified telemetry pipeline collecting metrics, logs, and distributed traces into dashboards.",
        variants: &[
            SeoVariant { id: "otel-lgtm", label: "OpenTelemetry + Grafana LGTM", note: "OTel Collector routes Metrics (Prometheus), Logs (Loki), Traces (Tempo) to Grafana." },
            SeoVariant { id: "elk-stack", label: "Elastic Stack (Beats + Logstash + ES + Kibana)", note: "Filebeat/Metricbeat -> Logstash -> Elasticsearch Cluster -> Kibana." },
        ],
    },
    SeoTemplate {
        id: "cicd-gitops",
        name: "CI/CD & Kubernetes GitOps Pipeline",
        vendor: "GitHub / Kubernetes",
        category: "DevOps & Obs",
        summary: "Automated build, security scan, container registry push, and Kubernetes GitOps rollout.",
        variants: &[
            SeoVariant { id: "k8s-gitops", label: "GitHub Actions -> Registry -> Kubernetes", note: "Git push triggers CI build, signed Docker image push, and K8s rollout." },
        ],
    },
    SeoTemplate {
        id: "deployment-strategy",
        name: "Blue-Green & Canary Deployment Architecture",
        vendor: "DevOps Pattern",
        category: "DevOps & Obs",
        summary: "Zero-downtime progressive release patterns with instant traffic cutover and automated rollback.",
        variants: &[
            SeoVariant { id: "blue-green", label: "Blue-Green Instant Cutover", note: "Instant 100% traffic switch from Blue to validated Green with 1-click rollback." },
            SeoVariant { id: "canary-rollout", label: "Progressive Canary (90/10)", note: "Shifts 10% traffic to Canary while monitoring error rates before promotion." },
        ],
    },
];

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub async fn robots_txt() -> Response {
    let body = "User-agent: *\nAllow: /\nAllow: /templates\nDisallow: /admin\nDisallow: /api/\n\nSitemap: https://draw.bohat.info/sitemap.xml\n";
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        body,
    )
        .into_response()
}

pub async fn sitemap_xml() -> Response {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    xml.push_str("  <url><loc>https://draw.bohat.info/</loc><changefreq>weekly</changefreq><priority>1.0</priority></url>\n");
    xml.push_str("  <url><loc>https://draw.bohat.info/templates</loc><changefreq>weekly</changefreq><priority>0.9</priority></url>\n");
    for t in SEO_TEMPLATES {
        xml.push_str(&format!(
            "  <url><loc>https://draw.bohat.info/templates/{}</loc><changefreq>monthly</changefreq><priority>0.8</priority></url>\n",
            t.id
        ));
    }
    xml.push_str("</urlset>\n");
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml,
    )
        .into_response()
}

pub async fn templates_index_page() -> Html<String> {
    let mut cards = String::new();
    for t in SEO_TEMPLATES {
        let first_var = t.variants.first().map(|v| v.id).unwrap_or("");
        let mut pills = String::new();
        for v in t.variants {
            pills.push_str(&format!(
                "<a class=\"pill\" href=\"/?template={}&amp;variant={}\">{}</a>",
                t.id,
                v.id,
                escape_html(v.label)
            ));
        }
        cards.push_str(&format!(
            r#"<article class="card" data-cat="{cat}" data-q="{q}">
  <div class="meta"><span class="cat">{cat}</span><span class="vendor">{vendor}</span></div>
  <h2><a href="/templates/{id}">{name}</a></h2>
  <p>{summary}</p>
  <div class="pills">{pills}</div>
  <div class="actions">
    <a class="btn primary" href="/?template={id}&amp;variant={first_var}">Open in Bohat Draw &rarr;</a>
    <a class="btn" href="/templates/{id}">Details</a>
  </div>
</article>"#,
            id = t.id,
            cat = escape_html(t.category),
            vendor = escape_html(t.vendor),
            name = escape_html(t.name),
            summary = escape_html(t.summary),
            pills = pills,
            first_var = first_var,
            q = escape_html(&format!("{} {} {} {}", t.name, t.vendor, t.category, t.summary).to_lowercase()),
        ));
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Architecture Diagram Templates (Kafka, K8s, AWS, Network, CQRS, Saga) — Bohat Draw</title>
<meta name="description" content="32 free version-aware system architecture &amp; design pattern diagram templates: Apache Kafka KRaft vs ZooKeeper, Confluent, Red Hat OpenShift, AWS MSK, Kubernetes Gateway API, VPC, CQRS, Saga, Outbox CDC. Edit free in 100% Rust/WASM.">
<link rel="canonical" href="https://draw.bohat.info/templates">
<meta property="og:title" content="32 Free Architecture Diagram Templates — Bohat Draw">
<meta property="og:description" content="Start from production-ready Kafka, Kubernetes, AWS, Network, AI RAG, and Design Pattern templates with 1-click transparent PNG/GIF/SVG export.">
<meta property="og:type" content="website">
<meta property="og:url" content="https://draw.bohat.info/templates">
<meta property="og:image" content="https://draw.bohat.info/og-preview.jpg">
<style>
  *{{box-sizing:border-box}} body{{margin:0;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;background:#f8fafc;color:#0f172a;line-height:1.5}}
  header{{background:#0f172a;color:#fff;padding:28px 20px;border-bottom:3px solid #0f766e}}
  .wrap{{max-width:1120px;margin:0 auto}}
  .nav{{display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;margin-bottom:18px}}
  .brand{{font-weight:800;font-size:18px;color:#fff;text-decoration:none}} .brand span{{color:#2dd4bf}}
  h1{{margin:0 0 8px;font-size:28px}} .sub{{color:#cbd5e1;margin:0;max-width:720px}}
  .bar{{display:flex;gap:10px;flex-wrap:wrap;margin:20px 0}}
  input{{flex:1;min-width:220px;padding:10px 14px;border:1px solid #cbd5e1;border-radius:8px;font-size:14px}}
  .grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:16px;padding:8px 0 48px}}
  .card{{background:#fff;border:1px solid #e2e8f0;border-radius:10px;padding:16px;display:flex;flex-direction:column;gap:10px;box-shadow:0 1px 3px rgba(15,23,42,.05)}}
  .meta{{display:flex;justify-content:space-between;font-size:11px;font-weight:600;text-transform:uppercase;letter-spacing:.03em}}
  .cat{{color:#0f766e}} .vendor{{color:#64748b}}
  .card h2{{margin:0;font-size:17px}} .card h2 a{{color:#0f172a;text-decoration:none}} .card h2 a:hover{{color:#0f766e}}
  .card p{{margin:0;font-size:13.5px;color:#475569}}
  .pills{{display:flex;flex-wrap:wrap;gap:6px}}
  .pill{{font-size:11.5px;padding:3px 8px;border-radius:999px;background:#f1f5f9;color:#1e293b;text-decoration:none;border:1px solid #cbd5e1}}
  .pill:hover{{background:#ccfbf1;border-color:#0f766e;color:#0f766e}}
  .actions{{margin-top:auto;display:flex;gap:8px;padding-top:6px}}
  .btn{{display:inline-block;padding:8px 12px;border-radius:6px;font-size:13px;font-weight:600;text-decoration:none;border:1px solid #cbd5e1;color:#0f172a;background:#fff}}
  .btn.primary{{background:#0f766e;border-color:#0f766e;color:#fff}} .btn.primary:hover{{background:#0d9488}}
  footer{{text-align:center;padding:24px;color:#64748b;font-size:13px;border-top:1px solid #e2e8f0}}
</style>
</head>
<body>
<header>
  <div class="wrap">
    <div class="nav">
      <a class="brand" href="/">Bohat <span>Draw</span></a>
      <a class="btn primary" href="/">Launch Blank Canvas &rarr;</a>
    </div>
    <h1>Architecture &amp; System Design Templates</h1>
    <p class="sub">32 version-aware, production-ready templates with configurable replica instances, transparent PNG/GIF/SVG export, and live AI MCP editing — 100% free in your browser.</p>
  </div>
</header>
<main class="wrap" style="padding:0 20px">
  <div class="bar">
    <input id="q" type="search" placeholder="Search Kafka, KRaft, Confluent, OpenShift, AWS MSK, Kubernetes, VPC, CQRS, Saga..." oninput="filter()">
  </div>
  <section class="grid" id="grid">{cards}</section>
</main>
<footer>Bohat Draw — 100% Rust &amp; WebAssembly Architecture Diagramming &middot; <a href="/">Open Studio</a></footer>
<script>
function filter(){{
  var v=(document.getElementById('q').value||'').toLowerCase().trim();
  var els=document.querySelectorAll('#grid .card');
  for(var i=0;i<els.length;i++){{
    els[i].style.display=(!v||els[i].dataset.q.indexOf(v)!==-1)?'flex':'none';
  }}
}}
</script>
</body>
</html>"#
    );
    Html(html)
}

pub async fn template_detail_page(Path(slug): Path<String>) -> Response {
    let Some(t) = SEO_TEMPLATES.iter().find(|item| item.id == slug) else {
        return (
            StatusCode::NOT_FOUND,
            Html("<h1>Template not found</h1><p><a href=\"/templates\">Browse all templates</a></p>".to_string()),
        )
            .into_response();
    };
    let first_var = t.variants.first().map(|v| v.id).unwrap_or("");
    let mut variant_cards = String::new();
    for v in t.variants {
        variant_cards.push_str(&format!(
            r#"<div class="vcard">
  <h3>{label}</h3>
  <p>{note}</p>
  <a class="btn primary" href="/?template={id}&amp;variant={vid}">Open This Version in Bohat Draw &rarr;</a>
</div>"#,
            id = t.id,
            vid = v.id,
            label = escape_html(v.label),
            note = escape_html(v.note),
        ));
    }

    let mut related = String::new();
    for r in SEO_TEMPLATES
        .iter()
        .filter(|x| x.id != t.id && x.category == t.category)
        .take(4)
    {
        related.push_str(&format!(
            "<a class=\"rel\" href=\"/templates/{}\">{}</a>",
            r.id,
            escape_html(r.name)
        ));
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{name} Template — Bohat Draw</title>
<meta name="description" content="{summary} Free editable template with transparent PNG, animated GIF, and SVG export.">
<link rel="canonical" href="https://draw.bohat.info/templates/{id}">
<meta property="og:title" content="{name} — Free Editable Template">
<meta property="og:description" content="{summary}">
<meta property="og:type" content="article">
<meta property="og:url" content="https://draw.bohat.info/templates/{id}">
<meta property="og:image" content="https://draw.bohat.info/og-preview.jpg">
<script type="application/ld+json">{{"@context":"https://schema.org","@type":"SoftwareApplication","name":"Bohat Draw - {name}","applicationCategory":"DeveloperApplication","operatingSystem":"Web","offers":{{"@type":"Offer","price":"0","priceCurrency":"USD"}}}}</script>
<style>
  *{{box-sizing:border-box}} body{{margin:0;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;background:#f8fafc;color:#0f172a;line-height:1.6}}
  header{{background:#0f172a;color:#fff;padding:24px 20px;border-bottom:3px solid #0f766e}}
  .wrap{{max-width:920px;margin:0 auto}}
  .nav{{display:flex;justify-content:space-between;align-items:center;margin-bottom:14px}}
  .brand{{font-weight:800;color:#fff;text-decoration:none}} .brand span{{color:#2dd4bf}}
  .crumb{{color:#94a3b8;font-size:13px;text-decoration:none}}
  h1{{margin:6px 0 8px;font-size:28px}} .sub{{color:#cbd5e1;margin:0 0 16px}}
  .btn{{display:inline-block;padding:10px 16px;border-radius:7px;font-size:14px;font-weight:600;text-decoration:none;border:1px solid #cbd5e1;color:#0f172a;background:#fff}}
  .btn.primary{{background:#0f766e;border-color:#0f766e;color:#fff}} .btn.primary:hover{{background:#0d9488}}
  main{{padding:28px 20px 56px}}
  .vgrid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:14px;margin:16px 0 28px}}
  .vcard{{background:#fff;border:1px solid #e2e8f0;border-radius:10px;padding:18px;display:flex;flex-direction:column;gap:10px}}
  .vcard h3{{margin:0;font-size:16px}} .vcard p{{margin:0;font-size:13.5px;color:#475569;flex:1}}
  .rels{{display:flex;flex-wrap:wrap;gap:8px;margin-top:10px}}
  .rel{{padding:7px 12px;background:#fff;border:1px solid #cbd5e1;border-radius:6px;text-decoration:none;color:#0f172a;font-size:13px}}
  .rel:hover{{border-color:#0f766e;color:#0f766e}}
</style>
</head>
<body>
<header>
  <div class="wrap">
    <div class="nav">
      <a class="brand" href="/">Bohat <span>Draw</span></a>
      <a class="crumb" href="/templates">&larr; All 32 Templates</a>
    </div>
    <div style="font-size:12px;color:#5eead4;font-weight:600;text-transform:uppercase">{cat} &middot; {vendor}</div>
    <h1>{name}</h1>
    <p class="sub">{summary}</p>
    <a class="btn primary" href="/?template={id}&amp;variant={first_var}">Open &amp; Customize Free &rarr;</a>
  </div>
</header>
<main class="wrap">
  <h2>Available Version &amp; Architecture Variants</h2>
  <div class="vgrid">{variant_cards}</div>
  <h2>Related {cat} Templates</h2>
  <div class="rels">{related}</div>
</main>
</body>
</html>"#,
        id = t.id,
        name = escape_html(t.name),
        vendor = escape_html(t.vendor),
        cat = escape_html(t.category),
        summary = escape_html(t.summary),
        first_var = first_var,
        variant_cards = variant_cards,
        related = related,
    );
    Html(html).into_response()
}
