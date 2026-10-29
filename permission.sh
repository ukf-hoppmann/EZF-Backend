#!/bin/bash

curl -i -sS -k -X POST "https://keycloak.localhost/realms/ldap-test/protocol/openid-connect/token" \
  -H "Authorization: Basic ZXpmLWJhY2tlbmQ6cXhwWFZ2T05FSnlYTlBRWE5nZkZmVWVmdmVDMEtPTDE=" \
  -H "Content-Type: application/x-www-form-urlencoded" \
  --data-urlencode "grant_type=urn:ietf:params:oauth:grant-type:uma-ticket" \
  --data-urlencode "audience=ezf-backend" \
  --data-urlencode "response_mode=decision" \
  --data-urlencode "permission_resource_format=uri" \
  --data-urlencode "permission=/getpatientlist#read" \
  --data-urlencode "permission_resource_matching_uri=true" \
  --data-urlencode "claim_token_format=urn:ietf:params:oauth:token-type:jwt" \
  --data-urlencode "claim_token=eyJjbGFpbS1pZHMiOiBbIkExMTg4MzRBLUQzNTMtNEY5OC1CNUE3LUU5MUJGMzM5MjhBRSIsICJGQTUxNDI3RC03QTJGLTQxQkUtOURBNi1GRDY3REUwNTc3N0QiXX0="
