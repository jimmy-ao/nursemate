# The API image that ECS Fargate runs (linux/arm64, Graviton).
# Build from backend/: docker build -t nursemate-api .

FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
RUN cargo build --locked --release --bin nursemate-api

# RDS certificate authorities for eu-west-3, so the API can verify the database.
FROM debian:trixie-slim AS certificates
ADD https://truststore.pki.rds.amazonaws.com/eu-west-3/eu-west-3-bundle.pem /rds-ca.pem

# No shell and no package manager, and it runs as a user without privileges.
FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /src/target/release/nursemate-api /nursemate-api
COPY --from=certificates --chmod=444 /rds-ca.pem /etc/ssl/rds-ca.pem
ENV BIND_ADDR=0.0.0.0:8080 DATABASE_CA_FILE=/etc/ssl/rds-ca.pem
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/nursemate-api"]
