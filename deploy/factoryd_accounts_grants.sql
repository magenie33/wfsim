-- THE FAIR TABLE reads device ownership and account age, never account secrets.
GRANT CONNECT ON DATABASE wfsim_accounts TO wfsim_factoryd;
GRANT SELECT (verifier, account) ON relation_account_compute_devices TO wfsim_factoryd;
GRANT SELECT (id, created_at) ON entity_accounts TO wfsim_factoryd;
GRANT SELECT ON state_recent_witness_links TO wfsim_factoryd;
GRANT SELECT ON relation_account_priority_codes TO wfsim_factoryd;
GRANT SELECT, UPDATE ON state_account_priority_credit TO wfsim_factoryd;
GRANT SELECT, INSERT ON record_priority_credit_entries TO wfsim_factoryd;
GRANT USAGE, SELECT ON SEQUENCE record_priority_credit_entries_id_seq TO wfsim_factoryd;
GRANT SELECT ON relation_account_campaign_joins, record_campaign_wishes TO wfsim_factoryd;
GRANT SELECT, UPDATE ON record_campaign_merit_pledges TO wfsim_factoryd;
