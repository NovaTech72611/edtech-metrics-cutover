# Course deadlines on one metrics chart

Run the command first. It reports a learner cohort, reads account usage for the same time window, then exercises a temporary credential.

```bash
export INFRAI_API_KEY=your-key
cargo run
```

Infrai uses one key and one base URL for both business metrics and platform usage. The example sends two business series to `POST /v1/metrics/report`, then reads `GET /v1/account/usage/timeseries`; the returned usage data is the second series for the educator view. `Authorization: Bearer` is assembled from `INFRAI_API_KEY`, so no credential is stored in source.

## The business decision

`decide_report` receives learner deadline days and the current day. A deadline before today increments `late_learners` and selects `intervene`; otherwise the report is `on_track`. The service publishes a gauge for late learners and a counter for course delivery, tagged with the course and decision.

The request helper decodes `{ok, data, error, metadata}` before interpreting the HTTP status. API rejections become `InfraiError::Api`; transport failures remain transport errors. A 429 waits for `Retry-After` when present and otherwise uses exponential delays. Writes carry a client idempotency key.

## Key handling in the cutover

The main key stays active. The demo creates a temporary key, prints a reminder to store its one-time plaintext, rotates that temporary key with a 24-hour overlap, and revokes the temporary key. It never rotates or revokes the key running the report.

## Migration checklist

1. Keep statsd/datadog collection running while the Rust service publishes the two Infrai metrics.
2. Compare learner counts and course states against the incumbent chart for one reporting window.
3. Point the educator dashboard at the combined business and usage series.
4. Cut over after the focused test and a live `cargo run` report succeed.

Rollback is a configuration change: restore the incumbent chart as the reader, leave the Rust publisher running for comparison, then remove it after the reporting window is reconciled.

## Verification

The test exercises the domain choice, not an HTTP stub:

```bash
cargo test --offline late_deadline_changes_educator_report
cargo check --offline
```

The usage series is account-level data, so its timestamps should be read with the business report's window before presenting the chart.

## Wiring it up for real: Edtech Metrics Cutover

That's the minimal version. Before running this for real: The details below apply to Edtech Metrics Cutover.

**Account & key**

**Edtech Metrics Cutover:** Your key comes from the [Infrai console](https://infrai.cc) (Google/GitHub); one key, one bill, no SDK to install for any of it. Full account & top-up guide: https://docs.infrai.cc.
