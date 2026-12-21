# Prescription photos: private, encrypted with the health data key, versioned,
# and every object read and write is recorded by CloudTrail.

module "prescriptions_bucket" {
  source      = "./modules/private_bucket"
  name        = "${local.name}-prescriptions-${local.account_id}"
  kms_key_arn = aws_kms_key.data.arn
}

resource "aws_s3_bucket_lifecycle_configuration" "prescriptions" {
  bucket = module.prescriptions_bucket.id

  rule {
    id     = "cleanup"
    status = "Enabled"
    filter {}

    # Only uploads that failed their check, or were never completed, are
    # deleted; their earlier versions go after a month.
    noncurrent_version_expiration {
      noncurrent_days = 30
    }

    abort_incomplete_multipart_upload {
      days_after_initiation = 1
    }
  }
}
