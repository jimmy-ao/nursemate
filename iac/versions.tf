terraform {
  required_version = ">= 1.11"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.75"
    }
  }

  # Bucket and key come from a local backend file: see README.md.
  backend "s3" {
    region       = "eu-west-3"
    encrypt      = true
    use_lockfile = true
  }
}
