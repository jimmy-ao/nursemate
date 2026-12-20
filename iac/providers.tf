# All health data stays in Paris (HDS).
provider "aws" {
  region = "eu-west-3"

  default_tags {
    tags = {
      Project     = "nursemate"
      Environment = var.environment
      ManagedBy   = "terraform"
    }
  }
}
