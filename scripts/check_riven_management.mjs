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
    $("riven-menu").querySelector("[data-rvid]").click();
    $("rv-rank").value = 4;
    $("rv-rank").dispatchEvent(new Event("input"));
    modal.querySelector(".jump-head button").click();
    await pause(300);
    const card = loadPresetList(RIVENS).find(p => p.id === ids[0]);
    const saved = card.state;
    const persisted = card.name === "Batch renamed" && saved.rank === 4 && !!saved.bonuses[0].id && !$("riven-quick-edit");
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
    return { inPlace, picker, persisted, chosen, sync, guarded,
      deleted: survivors.length === 1 && survivors[0].id === ids[2] && slots[0].mod == null };
  })()`);
  for (const [name, ok] of Object.entries(result)) app.check(name, ok);
} catch (error) {
  app.check("riven management", false, String(error));
}
await app.finish("riven management");
