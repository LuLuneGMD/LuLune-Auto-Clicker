// Zones and click points.

import { Button, Card, IconButton, NumberInput, Segmented, TextInput, Toggle, ToggleField, useCountdown } from "../components/ui";
import { api } from "../lib/api";
import { useLocale } from "../lib/locale";
import { toast, updateSettings, useApp, useSettings } from "../lib/store";
import type { ClickPoint, Zone, ZoneAction } from "../lib/types";
import { RunButton } from "./Clicker";

function move<T>(list: T[], from: number, to: number): T[] {
  if (to < 0 || to >= list.length) return list;
  const next = list.slice();
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(to, 0, item);
  return next;
}

function CursorWarning() {
  const { t } = useLocale();
  const caps = useApp((s) => s.capabilities);
  if (!caps || caps.cursorPosition) return null;
  return <p className="notice warning">{t("safety.noCursor")}</p>;
}

function ZoneRow({ zone, index }: { zone: Zone; index: number }) {
  const { t } = useLocale();
  const edit = (fn: (z: Zone) => void) =>
    updateSettings((d) => {
      const z = d.zones.list.find((x) => x.id === zone.id);
      if (z) fn(z);
    });
  const actions: { value: ZoneAction; label: string }[] = [
    { value: "stop", label: t("zones.stop") },
    { value: "pause", label: t("zones.pause") },
    { value: "start", label: t("zones.start") },
  ];
  return (
    <li className={`target-row zone-${zone.action}${zone.enabled ? "" : " off"}`}>
      <div className="row-head">
        <span className="swatch-dot" aria-hidden="true" />
        <TextInput
          label={t("common.name")}
          value={zone.name}
          placeholder={t("zones.unnamed", { n: index + 1 })}
          maxLength={40}
          onChange={(v) => edit((z) => (z.name = v))}
        />
        <Segmented size="sm" label={t("zones.title")} value={zone.action} options={actions} onChange={(v) => edit((z) => (z.action = v))} />
        <Toggle label={t("common.on")} checked={zone.enabled} onChange={(v) => edit((z) => (z.enabled = v))} />
        <IconButton icon="crosshair" title={t("zones.redraw")} onClick={() => void api.overlayOpen("zone", zone.id)} />
        <IconButton
          icon="trash"
          className="danger"
          title={t("common.delete")}
          onClick={() =>
            updateSettings((d) => {
              d.zones.list = d.zones.list.filter((z) => z.id !== zone.id);
            })
          }
        />
      </div>
      <div className="coords">
        {(["x", "y", "width", "height"] as const).map((k) => (
          <label key={k}>
            <span>{t(`zones.${k}`)}</span>
            <NumberInput
              label={t(`zones.${k}`)}
              value={zone[k]}
              min={k === "width" || k === "height" ? 1 : -100000}
              max={100000}
              width={88}
              onChange={(v) => edit((z) => (z[k] = v))}
            />
          </label>
        ))}
      </div>
    </li>
  );
}

export function ZonesPanel() {
  const { t } = useLocale();
  const s = useSettings();
  const z = s.zones;
  return (
    <div className="page-scroll">
      <div className="toolbar">
        <RunButton />
        <span className="grow" />
        <Button icon="eye" kind="ghost" onClick={() => void api.overlayOpen("preview")}>
          {t("safety.preview")}
        </Button>
        <Button icon="plus" onClick={() => updateSettings((d) => void d.zones.list.push({ id: "", name: "", x: 100, y: 100, width: 200, height: 150, action: "stop", enabled: true }))}>
          {t("zones.addManual")}
        </Button>
        <Button icon="crosshair" kind="primary" onClick={() => void api.overlayOpen("zone")}>
          {t("zones.draw")}
        </Button>
      </div>
      <Card
        title={t("zones.title")}
        icon="zones"
        aside={
          <Toggle
            label={t("zones.title")}
            checked={z.enabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.zones.enabled = v;
              })
            }
          />
        }
        muted={!z.enabled}
      >
        <p className="muted small">{t("zones.intro")}</p>
        <CursorWarning />
        {z.list.length === 0 ? (
          <p className="empty">{t("zones.empty")}</p>
        ) : (
          <ul className="target-list">
            {z.list.map((zone, i) => (
              <ZoneRow key={zone.id || i} zone={zone} index={i} />
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}

function PointRow({ point, index, count, active }: { point: ClickPoint; index: number; count: number; active: boolean }) {
  const { t } = useLocale();
  const edit = (fn: (p: ClickPoint) => void) =>
    updateSettings((d) => {
      const p = d.points.list.find((x) => x.id === point.id);
      if (p) fn(p);
    });
  return (
    <li className={`target-row point${active ? " active" : ""}`}>
      <div className="row-head">
        <span className="point-index">{index + 1}</span>
        <TextInput label={t("common.name")} value={point.name} placeholder={t("points.unnamed", { n: index + 1 })} maxLength={40} onChange={(v) => edit((p) => (p.name = v))} />
        <IconButton
          icon="up"
          title={t("common.moveUp")}
          disabled={index === 0}
          onClick={() =>
            updateSettings((d) => {
              d.points.list = move(d.points.list, index, index - 1);
            })
          }
        />
        <IconButton
          icon="down"
          title={t("common.moveDown")}
          disabled={index === count - 1}
          onClick={() =>
            updateSettings((d) => {
              d.points.list = move(d.points.list, index, index + 1);
            })
          }
        />
        <IconButton
          icon="trash"
          className="danger"
          title={t("common.delete")}
          onClick={() =>
            updateSettings((d) => {
              d.points.list = d.points.list.filter((p) => p.id !== point.id);
            })
          }
        />
      </div>
      <div className="coords">
        <label>
          <span>X</span>
          <NumberInput label="X" value={point.x} min={-100000} max={100000} width={84} onChange={(v) => edit((p) => (p.x = v))} />
        </label>
        <label>
          <span>Y</span>
          <NumberInput label="Y" value={point.y} min={-100000} max={100000} width={84} onChange={(v) => edit((p) => (p.y = v))} />
        </label>
        <label>
          <span>{t("points.clicks")}</span>
          <NumberInput label={t("points.clicks")} value={point.clicks} min={1} max={999999} width={84} onChange={(v) => edit((p) => (p.clicks = v))} />
        </label>
        <label title={t("points.radiusHint")}>
          <span>{t("points.radius")}</span>
          <NumberInput label={t("points.radius")} value={point.radius} min={0} max={9999} suffix={t("common.px")} width={84} onChange={(v) => edit((p) => (p.radius = v))} />
        </label>
      </div>
    </li>
  );
}

export function PointsPanel() {
  const { t } = useLocale();
  const s = useSettings();
  const runPoint = useApp((st) => (st.run.running ? st.run.point : null));
  const p = s.points;
  const [left, startCountdown] = useCountdown(3, async () => {
    const at = await api.cursorPosition();
    if (!at) {
      toast({ kind: "error", text: t("safety.noCursor") });
      return;
    }
    updateSettings((d) => {
      d.points.enabled = true;
      d.points.list.push({ id: "", name: "", x: at.x, y: at.y, clicks: d.points.newClicks, radius: d.points.newRadius });
    });
  });
  return (
    <div className="page-scroll">
      <div className="toolbar">
        <RunButton />
        <span className="grow" />
        <Button icon="clock" onClick={startCountdown} disabled={left > 0}>
          {left > 0 ? t("points.countdown", { n: left }) : t("points.addAtCursor")}
        </Button>
        <Button icon="crosshair" kind="primary" onClick={() => void api.overlayOpen("points")}>
          {t("points.pick")}
        </Button>
      </div>
      <Card
        title={t("points.title")}
        icon="points"
        aside={
          <Toggle
            label={t("points.title")}
            checked={p.enabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.points.enabled = v;
              })
            }
          />
        }
        muted={!p.enabled}
      >
        <p className="muted small">{t("points.intro")}</p>
        <CursorWarning />
        <ToggleField
          label={t("points.stopWhenComplete")}
          checked={p.stopWhenComplete}
          onChange={(v) =>
            updateSettings((d) => {
              d.points.stopWhenComplete = v;
            })
          }
        />
        <div className="field inline">
          <div className="field-text">
            <span className="field-label">{t("points.defaults")}</span>
          </div>
          <div className="field-control inline-controls">
            <NumberInput
              label={t("points.clicks")}
              value={p.newClicks}
              min={1}
              max={999999}
              width={80}
              suffix={t("run.clicks")}
              onChange={(v) =>
                updateSettings((d) => {
                  d.points.newClicks = v;
                })
              }
            />
            <NumberInput
              label={t("points.radius")}
              value={p.newRadius}
              min={0}
              max={9999}
              width={80}
              suffix={t("common.px")}
              onChange={(v) =>
                updateSettings((d) => {
                  d.points.newRadius = v;
                })
              }
            />
          </div>
        </div>
        {p.list.length === 0 ? (
          <p className="empty">{t("points.empty")}</p>
        ) : (
          <ol className="target-list">
            {p.list.map((point, i) => (
              <PointRow key={point.id || i} point={point} index={i} count={p.list.length} active={runPoint === i} />
            ))}
          </ol>
        )}
      </Card>
    </div>
  );
}
