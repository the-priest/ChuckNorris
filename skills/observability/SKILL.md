---
name: observability
description: Add logs, metrics, traces and alerts that help when something goes wrong at night, without drowning in them. Use for logging, monitoring, uptime checks, Prometheus or Grafana.
license: MIT
metadata:
  title: Knowing what an app is doing
  group: code
  credit: Chuck
  hint: logs, metrics, alerts
  files: prometheus.yml
  when: logging/logs/monitoring/metrics/tracing/alerting/alerts/observability/uptime/telemetry + @make/add/to this service/app/set up/for/service/server, prometheus/grafana/loki/opentelemetry/sentry/uptime kuma/healthcheck, how do i notice/how do i know/tell me/notify me/be notified/get notified + when my app is down/app is down/site is down/when it is down/down/fails
---

# Knowing what it's doing

Start with the question somebody will have at three in the morning: *Is it broken, for whom, since when, what changed, where?* Everything that doesn't help to answer it is ballast.

## The first hour, small project

1. **Asked from outside**: a check every minute from *another* place (Uptime Kuma on another machine, healthchecks.io, UptimeRobot) that opens a real page and looks for a word on it. Tells the phone after two failures.
2. `/health` that says 200 when it can work, with a time limit for each thing it looks at.
3. Errors with stack trace, grouped, in Sentry or GlitchTip. Knows the version, so a bad release is seen at once.
4. Things that run at night report when they're **done** (dead man's switch): silence is the alarm.
5. Warnings for disk 80 %, certificate 14 days, backup older than a day.

That is enough for most. The rest when it hurts.

## Logs

- One line per event, structured (JSON in production, readable at home), to stdout. Time in UTC, level, message, and fields: `request_id`, `user_id`, `duration_ms`, `status`.
- **One wide line per request** at the end, with everything about it, beats twenty narrow ones.
- A `request_id` from the first door through every service and job, also given back to the user in the error message.
- Levels: ERROR = somebody has to do something. WARN = odd, but dealt with. INFO = the story of the business. DEBUG = off.
- The message is always the same, what changes is a field: then it can be counted.
- **Never in it**: passwords, tokens, cookies, card numbers, whole bodies, more about people than needed. Filter at one place, and test it.
- Don't log an error and throw it on: it comes ten times. Rotate them, keep 14 to 30 days.

## Numbers

For every service four: how many requests, how many fail, how long (p50, p95, p99; **no averages**), how full (memory, connections, queue). Plus two or three of the business: orders per hour. That one tells you the truth when all others are green.

Prometheus: counters `_total` with `rate()`, histograms for times. Labels with few values: route *pattern*, status, never user id or address. Grafana: one page per service, those four on top, releases as lines.

Traces (OpenTelemetry) once several services take part and "where is the time spent?" can't be answered. Sample: all with errors, few of the rest.

## Alarms

- Only for what **users feel** and somebody can do something about *now*. "Error rate over 2 % for 5 minutes", not "CPU at 85 %".
- Each one with: what does it mean, where do I look, what do I do first (runbook link).
- An alarm nobody acted on three times gets changed or deleted. Tired people overlook the real one.

## Prove it

Break it on purpose: stop the database, throw an error, fill the queue. Does the alarm come, in how many minutes, and does what you see lead to the cause? Is there a password in the logs (`grep -iE 'password|authorization|token'`)? What does it cost per month?
