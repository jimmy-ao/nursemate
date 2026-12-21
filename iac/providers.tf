locals {
  default_tags = {
    Project     = "nursemate"
    Environment = var.environment
    ManagedBy   = "terraform"
  }
}

# All health data stays in Paris (HDS).
provider "aws" {
  region = "eu-west-3"

  default_tags {
    tags = local.default_tags
  }
}

# CloudFront only takes certificates and WAF rules from us-east-1. Nothing
# here holds health data: only the static website.
provider "aws" {
  alias  = "us_east_1"
  region = "us-east-1"

  default_tags {
    tags = local.default_tags
  }
}

# The account that holds the parent domain's zone (archnops.com), where the
# NS records for this domain go. Only Route 53 records are changed there.
provider "aws" {
  alias   = "parent_dns"
  region  = "us-east-1"
  profile = var.parent_dns_profile

  dynamic "assume_role" {
    for_each = var.parent_dns_role_arn == null ? [] : [1]

    content {
      role_arn     = var.parent_dns_role_arn
      session_name = "terraform-nursemate-${var.environment}"
    }
  }

  default_tags {
    tags = local.default_tags
  }
}

# Backup copies stay in the EEA (Frankfurt).
provider "aws" {
  alias  = "backup"
  region = "eu-central-1"

  default_tags {
    tags = local.default_tags
  }
}
