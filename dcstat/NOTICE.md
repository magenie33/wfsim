# NOTICE

Sim.DCStat is a deployment copy of the contributor-points statistics tool
maintained by kenan. Distributed under AGPL-3.0 (`LICENSE`). Copyright remains
with the author; contribution terms follow the WFSim project CLA.

Derived material:

- `site/vendor/` contains the WFSim contributor-stats userscript and its
  deployment patches (`apply-patch.js`), generated from the upstream userscript
  of the same project.
- `site/download/wfsim-contrib-stats.user.js` is a packaged copy of that
  userscript.
- No npm package or vendored library beyond those files: `server/server.js`
  uses Node.js built-ins only.

No user data, credential, deployment path or service configuration of the
production instance is included. `server/data/sample.json` is synthetic and
produced by `server/tools/make-sample.mjs`.
