FROM hashicorp/terraform:1.15.8 AS terraform
FROM docker:27.5.1-dind
RUN apk add --no-cache --upgrade openssh-server openssh-client-default openssh-client-common curl jq util-linux
COPY --from=terraform /bin/terraform /usr/local/bin/terraform
COPY --chmod=755 local-rca-deploy/deploy /usr/local/bin/deploy-rca-test
COPY local-rca-deploy/sshd_config /etc/ssh/sshd_config
COPY --chmod=755 local-rca-deploy/start /usr/local/bin/start-rca-deploy
COPY local-rca/main.tf local-rca/variables.tf local-rca/versions.tf local-rca/.terraform.lock.hcl /opt/rca-terraform/
ENTRYPOINT ["/usr/local/bin/start-rca-deploy"]
