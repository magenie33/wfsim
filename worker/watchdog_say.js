// SPDX-License-Identifier: AGPL-3.0-or-later
// WHAT THE WATCHDOG WRITES DOWN (worker/factory.js `watchdog`, `watchdog_said`):
// a level, what happened, whether it is healthy and what to do, then the raw
// finding. Chinese, because the owner may read it; the raw finding stays English.

/// 🔴 needs someone now, 🟡 watch whether it clears, 🟢 progress only.
const LEVEL = { act: "🔴 要处理", watch: "🟡 留意", info: "🟢 进度" };

const hoursAgo = (at, now) => Math.max(0, (now - Date.parse(at)) / 3_600_000);
const fmtHours = (h) => (h < 1 ? `${Math.round(h * 60)} 分钟` : `${h < 10 ? h.toFixed(1) : Math.round(h)} 小时`);

/// A FINDING AS TEXT. Every kind `audit` and `watchdog` produce has a line here;
/// one without falls back to the raw finding under 🟡, never to silence.
export function watchdogText(f, now = Date.now()) {
  const [level, title, body] = describe(f, now);
  return `${LEVEL[level]} · ${title}\n${body}\n\`\`\`\n${f.kind} ${JSON.stringify(f)}\n\`\`\``;
}

const cellName = (ruler) => ruler.replace("__", " · ");

function describe(f, now) {
  if (f.kind.startsWith("watchdog_failed:")) {
    return ["act", "看门狗检查未完成",
      `${f.kind.slice("watchdog_failed:".length)} 步骤失败（${f.code}），这一项的状态未知；其余检查结果见本轮记录。` +
      "\n异常：没有告警不能据此视为正常。叫 agent 查该步骤和数据库耗时。"];
  }
  if (f.kind.startsWith("stalled:")) {
    return ["act", `${f.producer} 类任务派不出去`,
      `${f.at_least ? "至少 " : ""}${f.questions} 个已过期的 ${f.producer} 题半小时内一个回答都没有，同时有 ${f.witnesses_active} 台机器在干别的活（${f.at_least ? "本次检查中" : ""}最早到期已 ${fmtHours(hoursAgo(f.oldest_due, now))}）。` +
      `\n异常：这类题没被派给任何人。叫 agent 查派发。`];
  }
  if (f.kind === "measurement_attribution") {
    return ["act", "配装成绩署名异常",
      `最近的成绩抽样中，${f.missing} 条缺少署名，${f.invalid} 条参与顺序异常。请核对成绩版本和已采纳的计算记录。`];
  }
  if (f.kind === "starved") {
    const mins = Math.round(f.window_seconds / 60);
    return ["act", "机器在线却领不到活",
      `近 ${mins} 分钟 ${f.asking} 台机器来要活，只交回 ${f.answered} 个答案，正被领着的题 ${f.held} 个；服务器上还有 ${f.waiting} 行没派出去。` +
      `
异常：派单卡住了。叫 agent 查 factory_take 和 board_sync 的耗时，以及 state_compute_scheduling 表的统计是否过期。`];
  }
  if (f.kind === "orders_depleted") {
    const mins = Math.round(f.window_seconds / 60);
    return ["act", "算力订单即将耗尽",
      `近 ${mins} 分钟 ${f.asking} 台机器来要活，服务器上仅剩 ${f.waiting} 行待派单（正被领着 ${f.held} 行，交回 ${f.answered} 个答案）。` +
      "\n异常：订单池见底，继续消耗会导致志愿者空转。叫 agent 查 wfsim-factoryd 补单游标、board_autofill_* 参数与 entity_board_orders。"];
  }
  if (f.kind === "refused_rows") {
    const ids = f.sample.map((s) => s.question).join("，");
    return ["act", "客户端引擎拒绝计算的题已撤回",
      `${f.questions} 个题被多个不同的人报告"引擎拒绝"（/api/board/order 返回 ok:false），已自动撤回。例：${ids}。` +
      `\n异常：有不合准入的配装进了队列。叫 agent 查是哪条排队路径放进来的。`];
  }
  if (f.kind === "nondeterministic") {
    return ["act", "结果不确定的题",
      `${f.questions} 个题：要么几台机器各给一个不同答案，要么 24 小时内官方结算后发现没有志愿者答对。` +
      `\n异常：引擎或客户端可能有不确定性。叫 agent 查。`];
  }
  if (f.kind === "unsettled") {
    const pending = f.disputes + f.unstable;
    return [pending ? "act" : "watch", "等待官方复核超过两小时",
      `已确认待抽查 ${f.checks} 条，争议 ${f.disputes} 条，结果不稳定 ${f.unstable} 条。抽查不会扣除已结算的贡献。请核实官方复核渠道是否启用及最近一次成功处理时间。`];
  }
  if (f.kind === "overdue") {
    const oldest = f.producers.reduce((m, p) => Math.max(m, hoursAgo(p.oldest_due, now)), 0);
    const by = f.producers.map((p) => `${p.producer} ${p.at_least ? "至少 " : ""}${p.questions}`).join("，");
    return ["watch", "过了截止时间还没做的题",
      `${f.at_least ? "至少 " : ""}${f.questions} 个题已过截止时间（${by}），${f.at_least ? "本次检查中" : ""}最久的超期 ${fmtHours(oldest)}。` +
      `\n高峰时偶尔出现可以等；连续几轮还在，说明志愿者和官方后备都跟不上，要加算力或叫 agent 查派发。`];
  }
  if (f.kind === "disagreeing") {
    const top = f.owners.map((o) => `${o.owner ?? "未认领"} ${o.differ}/${o.answers}（${o.devices} 台）`).join("，");
    return ["act", "客户端与事实不符",
      `过去 1 小时引擎 ${f.engine} 上 ${f.answers} 个回答里 ${f.differ} 个不一致（${Math.round((100 * f.differ) / f.answers)}%）。最多的：${top}。` +
      `\n异常：可能是新发布或某个客户端改了数字。只集中在一个 owner 多半是他的客户端；分散在很多人说明是发布。叫 agent 查。`];
  }
  if (f.kind === "cells_filling") {
    const still = f.cells.filter((c) => c.owed > 0 && !c.recent);
    const lines = f.cells.map((c) => {
      const done = c.measured + c.owed, pct = done ? Math.round((100 * c.measured) / done) : 100;
      const eta = !c.recent ? "没在动" : c.paced ? `约 ${fmtHours((c.owed / c.paced) * c.pace_hours)}（按近 ${c.pace_hours} 小时）` : "—";
      return `${cellName(c.ruler)}  ${c.measured}/${done}  ${pct}%  +${c.recent}/${c.recent_hours}h  ${eta}`;
    });
    const verdict = still.length
      ? `异常：${still.map((c) => cellName(c.ruler)).join("、")} ${f.cells[0].recent_hours} 小时一行都没算出来。叫 agent 查这个场景的行有没有派出去。`
      : `正常：每格都在动。剩余会随每轮排队增加，预计时间只按已排队的算。某格 ${f.cells[0].recent_hours} 小时没动会升为 🔴。`;
    return [still.length ? "act" : "info", "新场景填充中", `\`\`\`\n格子  已算/总数  进度  最近  预计剩余\n${lines.join("\n")}\n\`\`\`\n${verdict}`];
  }
  if (f.kind.startsWith("idle:")) return idleSaid(f, now);
  return ["watch", f.kind, "看门狗没有这一类的说明，原始数据见下。"];
}

/// HOW MANY IDLE DEVICES ARE LISTED BY NAME; the rest are counted.
const IDLE_LISTED = 10;
function idleSaid(f, now) {
  const line = (x) => {
    const last = x.last_answer ? `${fmtHours(hoursAgo(x.last_answer, now))}前` : "6 小时内没有";
    return `${x.device.slice(0, 8)} · ${x.label || "未认领"} · 引擎 ${x.engine} 协议 ${x.protocol} · ${x.lanes ?? "?"} 核 · 近 1 小时请求 ${x.asks} 次 · 上次交结果 ${last}`;
  };
  const list = f.devices.slice(0, IDLE_LISTED).map(line).join("\n")
    + (f.devices.length > IDLE_LISTED ? `\n……另有 ${f.devices.length - IDLE_LISTED} 台` : "");
  const head = `在线 ${f.online} 台里有 ${f.devices.length} 台`;
  if (f.kind === "idle:old_engine") {
    return ["watch", "设备停在旧引擎上，拿不到单",
      `${head}还在用旧引擎来要单，服务端只认 ${f.served}，给不了它们活。\n\`\`\`\n${list}\n\`\`\`\n` +
      "网页闲置 10 分钟会自己刷新，桌面版闲置 10 分钟会自己重启进新版；协议 7 或更老、几天没交过结果的，多半是很久没碰的老页面、更新失败的桌面版或第三方客户端。认领了的可以找设备主人刷新或更新。"];
  }
  if (f.kind === "idle:asking_loop") {
    return ["watch", "设备频繁请求却不接单",
      `${head}每小时请求超过 ${f.loop_per_hour} 次（官方页面没单时最多每分钟一次），30 分钟内一个结果都没交。\n\`\`\`\n${list}\n\`\`\`\n` +
      "官方页面不会这样，多半是第三方客户端的毛病（比如一直发\"不要单\"的请求）。联系客户端作者。"];
  }
  const many = f.devices.length * 10 >= f.online;
  return [many ? "act" : "watch", "设备在线但没在算",
    `${head}用的是当前引擎、在来要单，但 30 分钟内手里没单、也没交过结果。\n\`\`\`\n${list}\n\`\`\`\n` +
    (many ? "异常：占在线设备一成以上，像是派单出了问题。叫 agent 查派单。"
      : "零星几台多半是那台机器自己的问题（浏览器计算线程起不来、拿到单又交回）。持续出现或变多就叫 agent 查。")];
}
