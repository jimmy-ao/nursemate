# /// script
# requires-python = ">=3.10"
# dependencies = ["diagrams"]
# ///
"""NurseMate architecture diagram.

Regenerate after any architecture change (requires Graphviz: `brew install graphviz`, and uv):
    cd docs/architecture && uv run architecture.py
Outputs architecture.png next to this file.
"""
from diagrams import Cluster, Diagram, Edge
from diagrams.aws.compute import ECR, Fargate
from diagrams.aws.database import RDS
from diagrams.aws.management import Cloudtrail, Cloudwatch
from diagrams.aws.network import Endpoint
from diagrams.aws.storage import Backup
from diagrams.aws.network import ALB, CloudFront, Route53
from diagrams.aws.security import ACM, WAF, Cognito, Guardduty, KMS, SecretsManager
from diagrams.aws.storage import S3
from diagrams.generic.device import Mobile
from diagrams.onprem.client import Users
from diagrams.onprem.iac import Terraform
from diagrams.onprem.vcs import Github

graph_attr = {"fontsize": "20", "pad": "0.5", "splines": "spline"}

with Diagram(
    "NurseMate architecture",
    filename="architecture",
    outformat="png",
    show=False,
    direction="LR",
    graph_attr=graph_attr,
):
    nurses = Mobile("iOS app\n(Swift, SwiftUI)")
    psc = Users("Pro Santé Connect\n(e-CPS, ANS)")
    web_users = Users("Web users\n(support, privacy, admin)")

    terraform = Terraform("Terraform\n(creates every AWS resource)")
    github = Github("GitHub Actions\n(main branch)")

    with Cluster("Shared Services account, eu-north-1 (Stockholm)"):
        state = S3("Shared Terraform state\n(one key per environment)")

    with Cluster("archnops account"):
        parent_dns = Route53("Route 53\narchnops.com")

    with Cluster("AWS eu-north-1 (Stockholm), EEA"):
        backup_copies = Backup("Backup copies\n(encrypted)")

    with Cluster("AWS eu-west-1 (Ireland), HDS v2 certified: all health data stays here, backups in EEA only"):
        dns = Route53("Route 53")
        cert = ACM("ACM\n(TLS certificates)")

        with Cluster("Edge"):
            waf = WAF("AWS WAF\n(website)")
            cdn = CloudFront("CloudFront")

        site = S3("S3\nReact + Vite static build\n(private, OAC)")
        rx = S3("S3 prescriptions\n(private, KMS, versioned)")
        auth = Cognito("Cognito (proposed)\nfederated with\nPro Santé Connect")

        with Cluster("VPC"):
            with Cluster("Public subnets"):
                api_waf = WAF("AWS WAF\n(API)")
                alb = ALB("Application\nLoad Balancer")
            with Cluster("Private subnets (Multi-AZ)"):
                api = Fargate("Rust API\n(Axum) on ECS Fargate\n(Graviton)")
                db = RDS("RDS PostgreSQL\nMulti-AZ in prod, encrypted, TLS")
                endpoints = Endpoint("VPC endpoints\n(S3, ECR, logs,\nSecrets Manager)\nno internet route")

        with Cluster("Security and operations"):
            secrets = SecretsManager("Secrets Manager")
            kms = KMS("KMS\n(encrypts RDS, S3, secrets)")
            ecr = ECR("ECR\n(container images)")
            logs = Cloudwatch("CloudWatch\nlogs, metrics, alarms")
            trail = Cloudtrail("CloudTrail")
            gd = Guardduty("GuardDuty")
            backup = Backup("AWS Backup\n(daily)")

    web_users >> Edge(label="HTTPS") >> dns
    nurses >> Edge(label="HTTPS") >> dns
    parent_dns >> Edge(label="NS delegation", style="dotted") >> dns
    dns >> waf >> cdn
    cert - Edge(style="dotted") - cdn
    cdn >> Edge(label="static site") >> site
    # CloudFront must never carry health data, so the API has its own entry point.
    dns >> Edge(label="API") >> api_waf >> alb
    cert - Edge(style="dotted") - alb
    nurses >> Edge(label="sign in", style="dashed") >> auth
    auth >> Edge(label="OIDC", style="dashed") >> psc
    alb >> api >> Edge(label="SQLx, TLS") >> db
    api >> Edge(label="verify JWT", style="dashed") >> auth
    api >> Edge(style="dashed") >> secrets
    ecr >> Edge(style="dashed") >> api
    nurses >> Edge(label="prescription photo\n(pre-signed URL)", color="darkgreen") >> rx
    api >> Edge(label="issues pre-signed URLs,\nchecks uploads", style="dashed", color="darkgreen") >> rx
    terraform >> Edge(label="state, TLS", style="dashed") >> state
    api >> Edge(style="dashed") >> endpoints
    trail >> Edge(label="photo access\n(data events)", style="dotted") >> rx
    backup >> Edge(style="dotted") >> db
    backup >> Edge(style="dotted") >> rx
    backup >> Edge(label="copy", style="dashed") >> backup_copies
    github >> Edge(label="OIDC role:\nwebsite, images", style="dashed") >> site
