data "aws_caller_identity" "current" {}
data "aws_partition" "current" {}
data "aws_region" "current" {}

# The domain's public zone. After the first apply, its name servers
# (output name_servers) are added as NS records where the parent domain's
# DNS is kept, so the certificates can be validated.
resource "aws_route53_zone" "main" {
  name    = var.domain_name
  comment = "NurseMate ${var.environment}: website and API"

  lifecycle {
    # A new zone gets new name servers, which would break the delegation.
    prevent_destroy = true
  }
}

locals {
  name       = "nursemate-${var.environment}"
  account_id = data.aws_caller_identity.current.account_id
  production = var.environment == "prod"
  api_domain = "api.${var.domain_name}"
}
