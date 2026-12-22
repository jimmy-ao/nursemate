# The API image that AWS Lambda runs (linux/arm64, Graviton). The Lambda Web
# Adapter turns Lambda invocations into HTTP requests to the same Axum server
# that runs locally. Build from backend/: docker build -t nursemate-api .

FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
RUN cargo build --locked --release --bin nursemate-api

# RDS certificate authorities for eu-west-1, so the API can verify the database.
FROM debian:trixie-slim AS certificates
ADD https://truststore.pki.rds.amazonaws.com/eu-west-1/eu-west-1-bundle.pem /rds-ca.pem

# No shell and no package manager, and it runs as a user without privileges.
FROM gcr.io/distroless/cc-debian13:nonroot
# Lambda Web Adapter 1.1.0, pinned by digest. Lambda starts it as an extension;
# elsewhere it is unused.
COPY --from=public.ecr.aws/awsguru/aws-lambda-adapter:1.1.0@sha256:17cfd08eff1dfea3f6a9a1e9c65fdac80aa4919b6085e746615530f43f57d2f1 /lambda-adapter /opt/extensions/lambda-adapter
COPY --from=build /src/target/release/nursemate-api /nursemate-api
COPY --from=certificates --chmod=444 /rds-ca.pem /etc/ssl/rds-ca.pem
ENV BIND_ADDR=0.0.0.0:8080 DATABASE_CA_FILE=/etc/ssl/rds-ca.pem \
    AWS_LWA_PORT=8080 AWS_LWA_READINESS_CHECK_PATH=/health
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/nursemate-api"]
