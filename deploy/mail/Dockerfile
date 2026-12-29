# Stalwart's own command line, with a shell and jq around it for setup.sh.
FROM stalwartlabs/cli:2.0.2 AS cli

FROM alpine:3
RUN apk add --no-cache jq
COPY --from=cli /usr/local/bin/stalwart-cli /usr/local/bin/
COPY setup.sh /usr/local/bin/mail-setup
CMD ["mail-setup"]
