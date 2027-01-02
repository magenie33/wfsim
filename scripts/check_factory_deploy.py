"""Factory deployment uses one versioned artifact and explicit target credentials."""
import importlib.util
import io
import os
import re
from pathlib import Path
import tarfile
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("factory_deploy", Path(__file__).with_name("ship_factoryd.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

with patch.dict(os.environ, {"FACTORY_TARGET": "root@new-host", "FACTORY_SSH_KEY": "/key", "FACTORY_KNOWN_HOSTS": "/hosts"}, clear=True):
    assert module.target() == {"host": "root@new-host", "key": "/key", "known_hosts": "/hosts"}
with patch.dict(os.environ, {"FACTORY_TARGET": "root@new-host"}, clear=True):
    try:
        module.target()
        raise AssertionError("an incomplete target must fail")
    except SystemExit:
        pass
with patch.dict(os.environ, {"R2_ACCESS_KEY_ID": "only-one-value"}, clear=True):
    try:
        module.r2_token()
        raise AssertionError("partial credentials must fail")
    except SystemExit:
        pass
sql = module.index_sql()
assert sql.count("CREATE INDEX CONCURRENTLY IF NOT EXISTS") == 4
assert "CREATE INDEX CONCURRENTLY IF NOT EXISTS compute_scheduling_open_lease_end" in sql
assert "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS queue_calculation ON state_board_pending_work (build_id, ruler, mode);" in sql
assert "INCLUDE (measured_by)" in sql and re.search(r"WHERE\s+odd\s*=\s*1", sql)
assert "BEGIN" not in sql and "DROP" not in sql
assert "statistics_consumer_pages" not in sql
with tarfile.open(fileobj=io.BytesIO(module.bundle("c0ffee")), mode="r:gz") as archive:
    names = archive.getnames()
    for name in ["scripts/factoryd.mjs", "scripts/factory_capacity.mjs", "scripts/sigv4.mjs", "scripts/wasm_engine.mjs", "scripts/board_order_validator.mjs", "worker/contribution.js", "worker/build_admission.js", "worker/board_autofill.js", "worker/statistics_open.js",
                 "worker/statistics_provider.js", "worker/pg/statistics_projection.sql", "scripts/statistics_schema.mjs", "deploy/statistics_grants.sql", "data/locales.json", "COMMIT",
                 *[f"worker/task_{part}.js" for part in ("contract", "ledger", "dispatch", "usage", "verification", "delivery", "credit", "observation", "inventory")]]:
        assert name in names, name
    assert any(name.startswith("scripts/pg/node_modules/postgres/src/") for name in names)
    assert not any(name.startswith("private/") or name.endswith(".env") for name in names)
    assert archive.extractfile("COMMIT").read() == b"c0ffee\n"
print("factory deployment checks passed")
