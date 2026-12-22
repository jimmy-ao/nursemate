terraform {
  required_version = ">= 1.11"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.75"
    }
  }

  # The shared Archnops state bucket (Shared Services account, Stockholm).
  # Bucket, key and profile come from backend.hcl, never committed: see README.md.
  backend "s3" {
    region       = "eu-north-1"
    encrypt      = true
    use_lockfile = true
  }
}
