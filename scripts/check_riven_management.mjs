import { openApp } from "./cdp.mjs";

const app = await openApp();
try {
  await app.load("/weapons/Burston/rivens", 2500);
  const result = await app.evaluate(`(async () => {
    const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
    const ids = [newRiven(), newRiven(), newRiven()];
    const cards = loadPresetList(RIVENS);
    cards.forEach((card, index) => card.name = index < 2 ? "Batch card" : "Keep");
    storePresetList(RIVENS, cards);
    await refreshRivenNames();
    renderRivens();
    const go = async tab => {
      history.pushState({}, "", "/weapons/Burston/" + tab);
      await route();
    };
    await go("builder");
    slots[0].mod = RIVEN_PREFIX + ids[0];
    renderMods();
    const path = location.pathname;
    const edit = document.querySelector("#mod-slots [data-edit-riven]");
    const visible = edit.getClientRects().length > 0;
    edit.click();
    const modal = $("riven-quick-edit");
    const inPlace = visible && modal.open && path === location.pathname && activeRivenId() === ids[0];
    modal.querySelector(".cu-name").value = "Batch renamed";
    modal.querySelector(".cu-name").dispatchEvent(new Event("change"));
    modal.querySelector(".rv-pick").click();
    const picker = modal.contains($("riven-popover")) && !$("riven-popover").hidden;
    const pick = (slot, id) => {
      modal.querySelector('.rv-pick[data-slot="' + slot + '"]').click();
      $("riven-menu").querySelector('[data-rvid="' + id + '"]').click();
    };
    pick("0", "damage");
    pick("1", "heat");
    const roll = modal.querySelector('.rv-roll[data-slot="1"]');
    roll.value = 1.075;
    roll.dispatchEvent(new Event("input"));
    pick("0", "heat");
    const swapped = riven.bonuses[0].id === "heat" && riven.bonuses[0].roll === 1.075
      && riven.bonuses[1].id === "damage" && riven.bonuses[1].roll === 1;
    pick("malus", "critical_chance");
    modal.querySelector('.rv-pick[data-slot="0"]').click();
    const guardedRole = !$("riven-menu").querySelector('[data-rvid="critical_chance"]');
    closePopovers();
    pick("1", "critical_chance");
    const swappedRole = riven.malus.id === "damage" && riven.bonuses[1].id === "critical_chance";
    $("rv-rank").value = 4;
    $("rv-rank").dispatchEvent(new Event("input"));
    modal.querySelector(".jump-head button").click();
    await pause(300);
    const card = loadPresetList(RIVENS).find(p => p.id === ids[0]);
    const saved = card.state;
    const persisted = card.name === "Batch renamed" && saved.rank === 4 && saved.bonuses[0].roll === 1.075 && saved.malus.id === "damage" && !$("riven-quick-edit");
    await go("rivens");
    $("riven-filter").value = "batch";
    $("riven-filter").dispatchEvent(new Event("input"));
    const batch = key => $("riven-batch").querySelector('[data-batch="' + key + '"]').click();
    batch("all"); batch("off");
    const chosen = appraisalSelection.size === 2 && !appraisalSelection.has(ids[2]);
    const sync = loadPresetList(RIVENS).every(p => (p.cloud_sync === false) === appraisalSelection.has(p.id));
    batch("delete");
    const guarded = loadPresetList(RIVENS).length === 3;
    batch("confirmed");
    const survivors = loadPresetList(RIVENS);
    return { inPlace, picker, swapped, guardedRole, swappedRole, persisted, chosen, sync, guarded,
      deleted: survivors.length === 1 && survivors[0].id === ids[2] && slots[0].mod == null };
  })()`);
  for (const [name, ok] of Object.entries(result)) app.check(name, ok);
} catch (error) {
  app.check("riven management", false, String(error));
}
await app.finish("riven management");
