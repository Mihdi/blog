#!/usr/bin/env python3
"""Writes the Grafana dashboards, which are too repetitive to edit by hand."""
import json, pathlib

OUT = pathlib.Path(__file__).parent.parent / "deploy/grafana/dashboards"
PROM = {"type": "prometheus", "uid": "prometheus"}
PG = {"type": "grafana-postgresql-datasource", "uid": "visits"}


def panel(title, kind, w, h, source, queries, unit=None, options=None, custom=None):
    targets = []
    for i, q in enumerate(queries):
        text, legend = q if isinstance(q, tuple) else (q, "")
        t = {"refId": chr(65 + i), "datasource": source}
        if source is PROM:
            t |= {"expr": text, "legendFormat": legend or "__auto"}
            if kind in ("stat", "bargauge"):
                t |= {"instant": True}
        else:
            fmt = "time_series" if kind == "timeseries" else "table"
            t |= {"rawSql": text, "format": fmt, "rawQuery": True, "editorMode": "code"}
        targets.append(t)
    defaults = {"custom": custom or {}}
    # Grafana paints everything above 80 red unless told otherwise.
    steps = [{"color": "green", "value": None}]
    if queries == [("up", "{{job}}")]:
        steps = [{"color": "red", "value": None}, {"color": "green", "value": 1}]
    defaults["thresholds"] = {"mode": "absolute", "steps": steps}
    if unit:
        defaults["unit"] = unit
    return {"title": title, "type": kind, "datasource": source, "targets": targets,
            "gridPos": {"w": w, "h": h}, "options": options or {},
            "fieldConfig": {"defaults": defaults, "overrides": []}}


def dashboard(uid, title, panels, since):
    x = y = row = 0
    for i, p in enumerate(panels):
        g = p["gridPos"]
        if x + g["w"] > 24:
            x, y, row = 0, y + row, 0
        g |= {"x": x, "y": y}
        x, row, p["id"] = x + g["w"], max(row, g["h"]), i + 1
    (OUT / f"{uid}.json").write_text(json.dumps({
        "uid": uid, "title": title, "tags": ["blog"], "timezone": "browser", "schemaVersion": 41,
        "refresh": "1m", "time": {"from": since, "to": "now"}, "panels": panels,
        "links": [{"type": "dashboards", "tags": ["blog"], "title": "", "asDropdown": False}],
    }, indent=1) + "\n")


W = "$__timeFilter(at)"
bars = {"drawStyle": "bars", "fillOpacity": 70, "lineWidth": 0}
ALL = {"reduceOptions": {"values": True, "calcs": ["lastNotNull"], "fields": ""}, "displayMode": "basic", "orientation": "horizontal"}


def one(sql):
    return f"SELECT {sql} FROM visits WHERE {W}"


def ranking(what, extra=""):
    return (f"SELECT {what} AS name, count(*) AS views FROM visits "
            f"WHERE {W} AND kind = 'view' {extra} GROUP BY 1 ORDER BY 2 DESC LIMIT 12")


dashboard("readers", "Readers", [
    panel("Visitors", "stat", 6, 4, PG, [one("count(DISTINCT visitor)")]),
    panel("Pages seen", "stat", 6, 4, PG, [one("count(*) FILTER (WHERE kind = 'view')")]),
    panel("Read to the end", "stat", 6, 4, PG,
          [one("avg((depth >= 90)::int) FILTER (WHERE kind = 'read')")], "percentunit"),
    panel("Typical reading time", "stat", 6, 4, PG,
          [one("percentile_cont(0.5) WITHIN GROUP (ORDER BY seconds) FILTER (WHERE kind = 'read')")], "s"),
    panel("Visitors and pages by day", "timeseries", 24, 8, PG, [
        f"SELECT $__timeGroupAlias(at, '1d', 0), count(DISTINCT visitor) AS visitors, "
        f"count(*) FILTER (WHERE kind = 'view') AS pages FROM visits WHERE {W} GROUP BY 1 ORDER BY 1"],
        custom=bars),
    panel("Articles", "table", 14, 10, PG, [
        "SELECT slug AS article, count(*) FILTER (WHERE kind = 'view') AS views, "
        "count(DISTINCT visitor) AS visitors, round(avg(depth)) AS \"average depth %\", "
        "round(percentile_cont(0.5) WITHIN GROUP (ORDER BY seconds)) AS \"typical seconds\" "
        f"FROM visits WHERE {W} AND slug IS NOT NULL GROUP BY 1 ORDER BY 2 DESC LIMIT 50"]),
    panel("Where they come from", "bargauge", 10, 10, PG,
          [ranking("coalesce(referrer, 'direct')")], options=ALL),
    panel("Languages", "bargauge", 8, 8, PG, [ranking("lang")], options=ALL),
    panel("Devices", "bargauge", 8, 8, PG, [ranking("device")], options=ALL),
    panel("Pages", "bargauge", 8, 8, PG, [ranking("page")], options=ALL),
    panel("Hours of the day", "barchart", 12, 8, PG, [
        "SELECT to_char(at, 'HH24') AS hour, count(*) AS views FROM visits "
        f"WHERE {W} AND kind = 'view' GROUP BY 1 ORDER BY 1"]),
    panel("Searches", "timeseries", 12, 8, PROM,
          [('sum by (found) (increase(blog_searches_total[1h]))', "found: {{found}}")], custom=bars),
], "now-30d")

RATE = "rate(blog_http_request_duration_seconds_bucket[5m])"
dashboard("machinery", "Machinery", [
    panel("Parts that answer", "stat", 9, 4, PROM, [("up", "{{job}}")]),
    panel("Published articles", "stat", 5, 4, PROM, ['blog_articles{state="published"}']),
    panel("Media", "stat", 5, 4, PROM, ["blog_media_bytes"], "bytes"),
    panel("Mails waiting", "stat", 5, 4, PROM, ["blog_mail_queue"]),
    panel("Requests by route", "timeseries", 12, 8, PROM,
          [("sum by (route) (rate(blog_http_request_duration_seconds_count[5m]))", "{{route}}")], "reqps"),
    panel("Time to answer", "timeseries", 12, 8, PROM, [
        (f"histogram_quantile({q}, sum by (le) ({RATE}))", f"p{int(q * 100)}") for q in (.5, .95, .99)], "s"),
    panel("Refusals and errors", "timeseries", 12, 8, PROM, [
        ('sum by (status) (rate(blog_http_request_duration_seconds_count{status=~"[45].."}[5m]))', "{{status}}")], "reqps"),
    panel("Contact messages and mails", "timeseries", 12, 8, PROM, [
        ("sum by (outcome) (increase(blog_contact_messages_total[1h]))", "message {{outcome}}"),
        ("sum by (outcome) (increase(blog_mails_total[1h]))", "mail {{outcome}}")], custom=bars),
    panel("API memory", "timeseries", 8, 8, PROM, ['process_resident_memory_bytes{job="api"}'], "bytes"),
    panel("Database connections", "timeseries", 8, 8, PROM,
          [("sum by (datname) (pg_stat_database_numbackends{datname=~\"blog|keycloak\"})", "{{datname}}")]),
    panel("nginx connections", "timeseries", 8, 8, PROM, [("nginx_connections_active", "active")]),
], "now-6h")
