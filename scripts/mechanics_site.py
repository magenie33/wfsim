#!/usr/bin/env python3
"""Render docs/mechanics/ into static HTML pages and markdown twins for site/."""

from __future__ import annotations

import html as html_mod
import json
import re
from pathlib import Path
from typing import Callable
from urllib.parse import quote, urlsplit

import yaml

YAML_LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)

# Common English words that collide with weapon names in general prose.
EN_SKIP = frozenset({
    "Bo", "Fang", "Gaze", "Heat", "Jaw", "Mire", "Pox", "Seer", "Viper",
    "Flux", "Sonic", "Dual", "Twin", "Prime", "Wraith", "Vandal", "Prisma",
    "Kuva", "Tenet", "Coda", "Arca", "Dex", "Sancti", "Secura", "Synoid",
    "Telos", "Vaykor", "Rakta",
})

# Short Chinese words that collide with non-weapon prose.
ZH_SKIP = frozenset({"翁", "毒", "光", "剑", "弓", "爪"})

# Safe shorthand aliases used in prose/tables, kept only if target exists in roster.
ZH_ALIASES = {
    "赤毒·努寇": "kuva_nukor",
    "普通努寇": "nukor",
    "信条·冷冻": "tenet_glaxion",
    "信条·循环": "tenet_cycron",
    "托里德": "torid",
    "野猪": "boar",
    "伊格尼斯": "ignis",
    "幻离子": "phantasma",
    "安培克斯": "amprex",
    "视使之触": "ocucor",
    "翠雀": "larkspur",
    "送葬者": "cortege",
    "虫置": "vermisplicer_primary",
    "凝目": "gaze_primary",
    "奏凯": "laetum",
    "兰卡": "lanka",
    "绝路": "rubico",
    "守望者": "vectis",
    "金工火神": "vulkar",
    "狙击特昂": "snipetron",
    "伯斯顿": "burston",
    "拉特昂": "latron",
    "席芭莉丝": "sybaris",
    "凤殁": "phenmor",
    "米特尔": "miter",
    "太始弓": "nataruk",
    "太史弓": "nataruk",
    "迅发电浆炮": "acceltra",
    "阿利乌双枪": "akarius",
    "异化者": "catabolyst",
    "光谱切割器": "spectra",
    "咖玛腕甲枪": "gammacor",
    "原子矿融炮": "atomos",
    "量子切割器": "quanta",
    "导热聚焦枪": "convectrix",
    "噬菌者": "phage",
    "安柏勒斯": "embolist",
    "盗贼": "furis",
    "赘骨": "onos",
    "阿索代": "athodai",
    "巴什穆": "basmu",
    "冰凇": "verglas",
    "猎豹": "panthera",
    "泰瑟步枪": "tazicor",
}

EN_SLOT_ALIASES = {
    "Gaze (Primary)": "gaze_primary",
    "Gaze (Secondary)": "gaze_secondary",
    "Vermisplicer (Primary Kitgun)": "vermisplicer_primary",
    "Vermisplicer (Primary)": "vermisplicer_primary",
    "Vermisplicer (Secondary Kitgun)": "vermisplicer_secondary",
    "Vermisplicer (Secondary)": "vermisplicer_secondary",
}

ZH_SLOT_ALIASES = {
    "凝目（主手）": "gaze_primary",
    "凝目（副手）": "gaze_secondary",
    "虫置（主手组装枪）": "vermisplicer_primary",
    "虫置（主手）": "vermisplicer_primary",
    "虫置（副手组装枪）": "vermisplicer_secondary",
    "虫置（副手）": "vermisplicer_secondary",
}

ZH_EXTRA_ALLOW = frozenset({
    "恐惧", "憎恨", "和谐", "战刃 Prime", "驱魔之刃", "翁 Prime",
})

EN_EXTRA_ALLOW = frozenset({
    "Gaze", "Pox", "Seer", "Viper",
})


MECH_LANGS: tuple[tuple[str, str, str], ...] = (
    ("en", "en", "en"),
    ("zh", "zh-Hans", "zh-Hans"),
    ("tc", "zh-Hant", "zh-Hant"),
    ("ja", "ja", "ja"),
    ("ko", "ko", "ko"),
    ("pt", "pt-BR", "pt"),
    ("es", "es", "es"),
    ("ru", "ru", "ru"),
)
LANG_CODES = tuple(code for code, _, _ in MECH_LANGS)
HTML_LANG_MAP = {code: hlang for code, hlang, _ in MECH_LANGS}
HREFLANG_MAP = {code: hfl for code, _, hfl in MECH_LANGS}

# Localized UI strings for chrome, callouts, creator citations, and fallback notice.
LOCALE_UI: dict[str, dict[str, str]] = {
    "en": {
        "arsenal": "Arsenal", "bench": "Benchmark", "mech": "Mechanics", "utility": "Utility",
        "comm": "Community", "method": "Method", "menu": "Menu", "settings": "Settings",
        "language": "Language", "theme_row": "Theme", "support": "Support", "usage": "Usage statistics", "support_title": "Support WFSim",
        "theme": "Toggle light / dark", "compute": "Help compute WFSim", "contrib": "Contributors",
        "projects": "Community Projects", "qq": "QQ group", "clan": "Clan", "copy_clan": "copy the clan name",
        "win_app": "Windows app", "dl_title": "Download the Windows app",
        "disclaimer": "WFSim is an unofficial fan project, not affiliated with or endorsed by Digital Extremes.",
        "toc": "On This Page", "weapons": "Weapons Referenced", "updated": "Updated",
        "copy_url": "Copy link", "copy_ai": "Copy full text", "copied": "Copied",
        "copy_ref": "Wiki <ref>", "copy_md": "Markdown link", "copy_credit": "Video / Post credit",
        "verified": "Calibrated in-game", "sim_tag": "Interactive Simulator",
        "save_png": "Save PNG", "saved_png": "Saved",
        "related": "Related Mechanics", "cite_title": "Cite & Reuse",
        "cite_note": "Free to quote, reference, or embed these diagrams in videos, guides, and wiki edits with attribution to WFSim.",
        "reuse_lbl": "Reuse policy",
        "myth": "MYTH", "reality": "REALITY",
        "tldr": "At a Glance — What Actually Matters", "build": "Build Impact", "note": "Note",
        "infobox": "Quick Facts · Synced with WFSim Engine", "full_index": "Full Weapon Index",
        "idx_eyebrow": "Every Hit Counts · Calibrated Reference",
        "art_eyebrow_prefix": "WFSim Mechanics",
        "fallback_note": "English version shown — this guide is not yet translated into this language. UI controls and weapon indexes remain localized.",
    },
    "zh": {
        "arsenal": "军械库", "bench": "基准榜", "mech": "机制", "utility": "工具",
        "comm": "社区", "method": "方法", "menu": "菜单", "settings": "设置",
        "language": "语言", "theme_row": "主题", "support": "支持", "usage": "使用统计", "support_title": "支持 WFSim",
        "theme": "切换浅色/深色主题", "compute": "为 WFSim 贡献算力", "contrib": "贡献者",
        "projects": "社区项目", "qq": "QQ 群", "clan": "氏族", "copy_clan": "复制氏族名",
        "win_app": "Windows 应用", "dl_title": "下载 Windows 应用",
        "disclaimer": "WFSim 是非官方粉丝项目，与 Digital Extremes 无关。",
        "toc": "本页目录", "weapons": "文中武器", "updated": "更新日期",
        "copy_url": "复制链接", "copy_ai": "复制全文", "copied": "已复制",
        "copy_ref": "Wiki 引用", "copy_md": "Markdown 链接", "copy_credit": "视频 / 专栏署名",
        "verified": "实测校准", "sim_tag": "交互试算器",
        "save_png": "保存 PNG", "saved_png": "已保存",
        "related": "相关机制百科", "cite_title": "引用与转载",
        "cite_note": "欢迎在视频、攻略与 Wiki 编辑中自由引用正文、数据或保存高清机制图，保留 WFSim 出处即可。",
        "reuse_lbl": "引用说明",
        "myth": "误区", "reality": "实际",
        "tldr": "核心结论速览", "build": "配装启示", "note": "说明",
        "infobox": "机制档案 · 与 WFSim 引擎同步", "full_index": "全武器索引表",
        "idx_eyebrow": "每一击都算数 · 实测校准机制百科",
        "art_eyebrow_prefix": "WFSim 机制百科",
        "fallback_note": "当前页面暂未提供该语言译文，已自动展示英文原版；导航与全武器索引仍保持本地化。",
    },
    "tc": {
        "arsenal": "軍械庫", "bench": "基準榜", "mech": "機制", "utility": "工具",
        "comm": "社群", "method": "方法", "menu": "選單", "settings": "設定",
        "language": "語言", "theme_row": "主題", "support": "支持", "usage": "使用統計", "support_title": "支持 WFSim",
        "theme": "切換淺色/深色主題", "compute": "為 WFSim 貢獻算力", "contrib": "貢獻者",
        "projects": "社群專案", "qq": "QQ 群", "clan": "氏族", "copy_clan": "複製氏族名",
        "win_app": "Windows 應用程式", "dl_title": "下載 Windows 應用程式",
        "disclaimer": "WFSim 是非官方粉絲專案，與 Digital Extremes 無關。",
        "toc": "本頁目錄", "weapons": "文中武器", "updated": "更新日期",
        "copy_url": "複製連結", "copy_ai": "複製全文", "copied": "已複製",
        "copy_ref": "Wiki 引用", "copy_md": "Markdown 連結", "copy_credit": "影片 / 專欄署名",
        "verified": "實測校準", "sim_tag": "互動試算器",
        "save_png": "儲存 PNG", "saved_png": "已儲存",
        "related": "相關機制百科", "cite_title": "引用與轉載",
        "cite_note": "歡迎在影片、攻略與 Wiki 編輯中自由引用內文、數據或儲存高清機制圖，保留 WFSim 出處即可。",
        "reuse_lbl": "引用說明",
        "myth": "迷思", "reality": "實際",
        "tldr": "核心結論速覽", "build": "配裝啟示", "note": "說明",
        "infobox": "機制檔案 · 與 WFSim 引擎同步", "full_index": "全武器索引表",
        "idx_eyebrow": "每一擊都算數 · 實測校準機制百科",
        "art_eyebrow_prefix": "WFSim 機制百科",
        "fallback_note": "目前暫無此語言譯文，已自動顯示英文原版；導覽與全武器索引維持本地化。",
    },
    "ja": {
        "arsenal": "アーセナル", "bench": "ベンチマーク", "mech": "メカニクス", "utility": "ツール",
        "comm": "コミュニティ", "method": "手法", "menu": "メニュー", "settings": "設定",
        "language": "言語", "theme_row": "テーマ", "support": "支援", "support_title": "WFSim を支援",
        "theme": "ライト / ダーク切替", "compute": "WFSim の計算に協力", "contrib": "貢献者",
        "projects": "コミュニティ計画", "qq": "QQ グループ", "clan": "クラン", "copy_clan": "クラン名をコピー",
        "win_app": "Windows アプリ", "dl_title": "Windows アプリをダウンロード",
        "disclaimer": "WFSim は非公式ファンプロジェクトであり、Digital Extremes とは無関係です。",
        "toc": "目次", "weapons": "登場武器", "updated": "更新日",
        "copy_url": "リンクをコピー", "copy_ai": "全文をコピー", "copied": "コピー済",
        "copy_ref": "Wiki <ref>", "copy_md": "Markdown リンク", "copy_credit": "動画 / 記事クレジット",
        "verified": "ゲーム内実測済", "sim_tag": "対話型試算器",
        "save_png": "PNG 保存", "saved_png": "保存済",
        "related": "関連メカニクス", "cite_title": "引用・転載",
        "cite_note": "WFSim への出典表記を添えれば、動画・解説記事・Wiki 編集への引用や図表の利用は自由です。",
        "reuse_lbl": "再利用ガイド",
        "myth": "誤解", "reality": "事実",
        "tldr": "要点まとめ", "build": "ビルドへの影響", "note": "補足",
        "infobox": "クイック仕様 · WFSim エンジン同期", "full_index": "全武器インデックス",
        "idx_eyebrow": "一撃一撃を、正確に · 実測準拠リファレンス",
        "art_eyebrow_prefix": "WFSim メカニクス",
        "fallback_note": "このガイドの日本語訳は未掲載のため英語版を表示しています。UI と武器一覧は日本語のまま利用できます。",
    },
    "ko": {
        "arsenal": "무기고", "bench": "벤치마크", "mech": "메커니즘", "utility": "도구",
        "comm": "커뮤니티", "method": "방법론", "menu": "메뉴", "settings": "설정",
        "language": "언어", "theme_row": "테마", "support": "후원", "support_title": "WFSim 후원",
        "theme": "라이트 / 다크 전환", "compute": "WFSim 연산 참여", "contrib": "기여자",
        "projects": "커뮤니티 프로젝트", "qq": "QQ 그룹", "clan": "클랜", "copy_clan": "클랜 이름 복사",
        "win_app": "Windows 앱", "dl_title": "Windows 앱 다운로드",
        "disclaimer": "WFSim은 비공식 팬 프로젝트이며 Digital Extremes와 무관합니다.",
        "toc": "목차", "weapons": "언급된 무기", "updated": "업데이트",
        "copy_url": "링크 복사", "copy_ai": "전문 복사", "copied": "복사됨",
        "copy_ref": "Wiki <ref>", "copy_md": "Markdown 링크", "copy_credit": "영상 / 글 출처",
        "verified": "인게임 실측", "sim_tag": "인터랙티브 시뮬레이터",
        "save_png": "PNG 저장", "saved_png": "저장됨",
        "related": "관련 메커니즘", "cite_title": "인용 및 재사용",
        "cite_note": "WFSim 출처를 표기하면 영상, 공략, 위키 편집에 본문과 도표를 자유롭게 인용할 수 있습니다.",
        "reuse_lbl": "재사용 안내",
        "myth": "오해", "reality": "사실",
        "tldr": "핵심 요약", "build": "모딩 영향", "note": "참고",
        "infobox": "핵심 사양 · WFSim 엔진 동기화", "full_index": "전체 무기 색인",
        "idx_eyebrow": "모든 타격이 의미를 가진다 · 실측 검증 백과",
        "art_eyebrow_prefix": "WFSim 메커니즘",
        "fallback_note": "이 문서는 아직 한국어로 번역되지 않아 영문 원문을 표시합니다. UI와 무기 색인은 한국어로 제공됩니다.",
    },
    "pt": {
        "arsenal": "Arsenal", "bench": "Benchmark", "mech": "Mecânicas", "utility": "Utilitários",
        "comm": "Comunidade", "method": "Método", "menu": "Menu", "settings": "Ajustes",
        "language": "Idioma", "theme_row": "Tema", "support": "Apoiar", "support_title": "Apoiar WFSim",
        "theme": "Alternar claro / escuro", "compute": "Ajudar a computar WFSim", "contrib": "Contribuidores",
        "projects": "Projetos da Comunidade", "qq": "Grupo QQ", "clan": "Clã", "copy_clan": "copiar nome do clã",
        "win_app": "App Windows", "dl_title": "Baixar aplicativo Windows",
        "disclaimer": "WFSim é um projeto não oficial de fãs, sem afiliação com a Digital Extremes.",
        "toc": "Nesta página", "weapons": "Armas citadas", "updated": "Atualizado",
        "copy_url": "Copiar link", "copy_ai": "Copiar texto", "copied": "Copiado",
        "copy_ref": "Wiki <ref>", "copy_md": "Link Markdown", "copy_credit": "Crédito vídeo / post",
        "verified": "Calibrado em jogo", "sim_tag": "Simulador Interativo",
        "save_png": "Salvar PNG", "saved_png": "Salvo",
        "related": "Mecânicas Relacionadas", "cite_title": "Citar e Reutilizar",
        "cite_note": "Livre para citar, referenciar ou usar os diagramas em vídeos, guias e wikis com crédito ao WFSim.",
        "reuse_lbl": "Política de reuso",
        "myth": "MITO", "reality": "FATO",
        "tldr": "Resumo — O que realmente importa", "build": "Impacto na Build", "note": "Nota",
        "infobox": "Ficha Técnica · Sincronizado com WFSim", "full_index": "Índice Completo de Armas",
        "idx_eyebrow": "Cada Acerto Conta · Referência Calibrada",
        "art_eyebrow_prefix": "WFSim Mecânicas",
        "fallback_note": "Exibindo versão em inglês — este guia ainda não foi traduzido para português. Controles e índices seguem localizados.",
    },
    "es": {
        "arsenal": "Arsenal", "bench": "Benchmark", "mech": "Mecánicas", "utility": "Utilidades",
        "comm": "Comunidad", "method": "Método", "menu": "Menú", "settings": "Ajustes",
        "language": "Idioma", "theme_row": "Tema", "support": "Apoyar", "support_title": "Apoyar WFSim",
        "theme": "Cambiar claro / oscuro", "compute": "Ayudar a calcular WFSim", "contrib": "Colaboradores",
        "projects": "Proyectos de la Comunidad", "qq": "Grupo QQ", "clan": "Clan", "copy_clan": "copiar nombre del clan",
        "win_app": "App Windows", "dl_title": "Descargar aplicación Windows",
        "disclaimer": "WFSim es un proyecto no oficial de fans, sin afiliación con Digital Extremes.",
        "toc": "En esta página", "weapons": "Armas citadas", "updated": "Actualizado",
        "copy_url": "Copiar enlace", "copy_ai": "Copiar texto", "copied": "Copiado",
        "copy_ref": "Wiki <ref>", "copy_md": "Enlace Markdown", "copy_credit": "Crédito vídeo / guía",
        "verified": "Calibrado en juego", "sim_tag": "Simulador Interactivo",
        "save_png": "Guardar PNG", "saved_png": "Guardado",
        "related": "Mecánicas Relacionadas", "cite_title": "Citar y Reutilizar",
        "cite_note": "Libre para citar, enlazar o incluir estos diagramas en vídeos, guías y wikis atribuyendo a WFSim.",
        "reuse_lbl": "Política de uso",
        "myth": "MITO", "reality": "REALIDAD",
        "tldr": "Resumen — Lo que importa", "build": "Impacto en la Build", "note": "Nota",
        "infobox": "Datos Clave · Sincronizado con WFSim", "full_index": "Índice Completo de Armas",
        "idx_eyebrow": "Cada Impacto Cuenta · Referencia Calibrada",
        "art_eyebrow_prefix": "WFSim Mecánicas",
        "fallback_note": "Mostrando versión en inglés — esta guía aún no está traducida al español. La interfaz y los índices siguen localizados.",
    },
    "ru": {
        "arsenal": "Арсенал", "bench": "Рейтинг", "mech": "Механики", "utility": "Утилиты",
        "comm": "Сообщество", "method": "Метод", "menu": "Меню", "settings": "Настройки",
        "language": "Язык", "theme_row": "Тема", "support": "Поддержать", "support_title": "Поддержать WFSim",
        "theme": "Светлая / тёмная тема", "compute": "Помочь расчётам WFSim", "contrib": "Участники",
        "projects": "Проекты сообщества", "qq": "Группа QQ", "clan": "Клан", "copy_clan": "скопировать имя клана",
        "win_app": "Приложение Windows", "dl_title": "Скачать приложение Windows",
        "disclaimer": "WFSim — неофициальный фан-проект, не связанный с Digital Extremes.",
        "toc": "Содержание", "weapons": "Упомянутое оружие", "updated": "Обновлено",
        "copy_url": "Копировать ссылку", "copy_ai": "Копировать текст", "copied": "Скопировано",
        "copy_ref": "Wiki <ref>", "copy_md": "Markdown-ссылка", "copy_credit": "Ссылка для видео / гайда",
        "verified": "Сверено в игре", "sim_tag": "Интерактивный симулятор",
        "save_png": "Скачать PNG", "saved_png": "Сохранено",
        "related": "Связанные механики", "cite_title": "Цитирование и использование",
        "cite_note": "Материалы и схемы можно свободно цитировать в видео, гайдах и вики с указанием источника WFSim.",
        "reuse_lbl": "Условия цитирования",
        "myth": "МИФ", "reality": "ФАКТ",
        "tldr": "Главное вкратце", "build": "Влияние на билд", "note": "Примечание",
        "infobox": "Краткая сводка · Синхронизировано с WFSim", "full_index": "Полный индекс оружия",
        "idx_eyebrow": "Каждый выстрел в счёт · Точный справочник",
        "art_eyebrow_prefix": "WFSim Механики",
        "fallback_note": "Показана английская версия — перевод этой статьи ещё не готов. Интерфейс и таблицы оружия локализованы.",
    },
}


def ui_t(lang: str, key: str) -> str:
    return LOCALE_UI.get(lang, LOCALE_UI["en"]).get(key, LOCALE_UI["en"][key])


def load_catalog(root: Path) -> dict:
    path = root / "docs" / "mechanics" / "catalog.yaml"
    return yaml.load(path.read_text(encoding="utf-8"), Loader=YAML_LOADER)


def load_locale_metas(root: Path) -> dict[str, dict]:
    """Load optional per-locale docs/mechanics/<lang>/meta.yaml files."""
    out: dict[str, dict] = {}
    for code in LANG_CODES:
        p = root / "docs" / "mechanics" / code / "meta.yaml"
        if p.exists():
            data = yaml.load(p.read_text(encoding="utf-8"), Loader=YAML_LOADER)
            if isinstance(data, dict):
                out[code] = data
    return out


def load_locale_weapon_names(root: Path) -> dict[str, dict[str, str]]:
    """Load DE official localized weapon names for every non-EN language."""
    out: dict[str, dict[str, str]] = {"en": {}}
    for code in LANG_CODES:
        if code == "en":
            continue
        p = root / "data" / "i18n" / code / "names.yaml"
        if p.exists():
            raw = yaml.load(p.read_text(encoding="utf-8"), Loader=YAML_LOADER)
            w = raw.get("weapons", {}) if isinstance(raw, dict) else {}
            if isinstance(w, dict):
                out[code] = w
                continue
        out[code] = {}
    return out


class WeaponLinker:
    """Longest-match-first linker mapping weapon names to /weapons/<Wiki_Name>."""

    def __init__(self, mapping: dict[str, tuple[str, str, str]], is_en: bool):
        self.mapping = mapping
        self.is_en = is_en
        names = sorted(mapping.keys(), key=lambda s: (-len(s), s))
        if not names:
            self.rx = None
        else:
            pat = "|".join(re.escape(n) for n in names)
            self.rx = re.compile(rf"(?<![A-Za-z0-9_])(?:{pat})(?![A-Za-z0-9_])")

    def link_plain_html(self, escaped_text: str, seen: dict[str, tuple[str, str]]) -> str:
        if not self.rx or not escaped_text:
            return escaped_text

        def repl(m: re.Match) -> str:
            label = m.group(0)
            href, canonical, icon = self.mapping[label]
            seen.setdefault(href, (canonical, icon))
            img = (
                f'<img class="wicon" src="{icon}" alt="" width="22" height="15" loading="lazy" decoding="async">'
                if icon
                else ""
            )
            return f'<a class="wlink" href="{href}">{img}<span>{label}</span></a>'

        return self.rx.sub(repl, escaped_text)

    def link_plain_md(self, text: str, site_url: str) -> str:
        if not self.rx or not text:
            return text

        def repl(m: re.Match) -> str:
            label = m.group(0)
            href, _, _ = self.mapping[label]
            return f"[{label}]({site_url}{href})"

        return self.rx.sub(repl, text)


def asset_icon_url(raw: str | None) -> str:
    if not raw:
        return ""
    name = raw[5:] if str(raw).startswith("wiki:") else str(raw)
    return "/img/" + quote(name + ".webp", safe="/._()-")


def resolve_zh_name(spec: dict, zh_weapons: dict) -> str | None:
    for key in (spec.get("id"), spec.get("inherits"), spec.get("transform_group")):
        if key and isinstance(zh_weapons.get(key), str):
            val = zh_weapons[key].strip()
            if val:
                return val
    return None


def resolve_icon(spec: dict, weapon_icons: dict) -> str:
    for key in (spec.get("id"), spec.get("inherits"), spec.get("transform_group")):
        if key and weapon_icons.get(key):
            return asset_icon_url(weapon_icons.get(key))
    return ""


def search_aliases_for(spec: dict) -> str:
    keys = {spec.get("id"), spec.get("inherits"), spec.get("transform_group")}
    extra = [alias for alias, wid in ZH_ALIASES.items() if wid in keys]
    return " ".join(extra)


def build_weapon_linkers(
    root: Path,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    locale_weapons: dict[str, dict[str, str]] | None = None,
) -> dict[str, WeaponLinker]:
    assets_raw = yaml.load(
        (root / "data" / "assets.yaml").read_text(encoding="utf-8"),
        Loader=YAML_LOADER,
    )
    weapon_icons = assets_raw.get("weapons", {}) if isinstance(assets_raw, dict) else {}
    if locale_weapons is None:
        locale_weapons = load_locale_weapon_names(root)

    by_id: dict[str, tuple[str, str, str]] = {}
    spec_by_id: dict[str, dict] = {}
    en_map: dict[str, tuple[str, str, str]] = {}
    for spec in roster_specs:
        wid = spec["id"]
        name = spec["name"]
        href = wiki_path_fn(spec)
        icon = resolve_icon(spec, weapon_icons)
        by_id[wid] = (href, name, icon)
        spec_by_id[wid] = spec
        for alt_id in (spec.get("inherits"), spec.get("transform_group")):
            if alt_id:
                by_id.setdefault(alt_id, (href, name, icon))
                spec_by_id.setdefault(alt_id, spec)
        if name not in EN_SKIP or name in EN_EXTRA_ALLOW:
            en_map[name] = (href, name, icon)

    for alias, wid in EN_SLOT_ALIASES.items():
        if wid in by_id:
            en_map[alias] = by_id[wid]

    linkers: dict[str, WeaponLinker] = {"en": WeaponLinker(en_map, is_en=True)}
    for code in LANG_CODES:
        if code == "en":
            continue
        w_names = locale_weapons.get(code, {})
        lmap: dict[str, tuple[str, str, str]] = {}
        min_len = 2 if code in ("zh", "tc", "ja", "ko") else 4
        for spec in roster_specs:
            wid = spec["id"]
            href, en_name, icon = by_id[wid]
            loc_name = resolve_zh_name(spec, w_names)
            if loc_name and len(loc_name) >= min_len and loc_name not in ZH_SKIP:
                lmap.setdefault(loc_name, (href, loc_name, icon))
            if en_name in en_map and len(en_name) >= 4:
                lmap.setdefault(en_name, (href, loc_name or en_name, icon))
        for alias, wid in EN_SLOT_ALIASES.items():
            if wid in by_id:
                href, en_disp, icon = by_id[wid]
                lmap.setdefault(alias, (href, resolve_zh_name(spec_by_id.get(wid, {}), w_names) or en_disp, icon))
        if code == "zh":
            for alias, wid in ZH_SLOT_ALIASES.items():
                if wid in by_id:
                    href, _, icon = by_id[wid]
                    lmap[alias] = (href, alias, icon)
            for alias, wid in ZH_ALIASES.items():
                if wid in by_id:
                    href, _, icon = by_id[wid]
                    spec = spec_by_id.get(wid, {})
                    display = resolve_zh_name(spec, w_names) or w_names.get(wid, alias)
                    lmap.setdefault(alias, (href, display, icon))
        linkers[code] = WeaponLinker(lmap, is_en=False)
    return linkers


HEADING_ID_RE = re.compile(r"^(.*?)\s*\{#([a-z0-9-]+)\}\s*$")


def split_heading_id(raw: str) -> tuple[str, str | None]:
    m = HEADING_ID_RE.match(raw.strip())
    if m:
        return m.group(1).strip(), m.group(2)
    return raw.strip(), None


def slugify_heading(text: str, used: set[str], fallback_idx: int) -> str:
    title, explicit = split_heading_id(text)
    if explicit:
        slug = explicit
    else:
        clean = re.sub(r"`|\*\*|\*", "", title).strip()
        ascii_part = re.sub(r"[^a-zA-Z0-9]+", "-", clean).strip("-").lower()
        slug = ascii_part if len(ascii_part) >= 3 else f"section-{fallback_idx}"
    base = slug
    n = 2
    while slug in used:
        slug = f"{base}-{n}"
        n += 1
    used.add(slug)
    return slug


INLINE_RE = re.compile(
    r"(\*\*`[^`]+`\*\*|\*\*[^*\n]+\*\*|`[^`]+`|\*[^*\n]+\*|\[[^\]]+\]\([^)]+\))"
)


def render_inline_html(
    text: str,
    linker: WeaponLinker | None,
    seen: dict[str, str],
    allow_links: bool = True,
) -> str:
    out: list[str] = []
    pos = 0
    for m in INLINE_RE.finditer(text):
        if m.start() > pos:
            chunk = html_mod.escape(text[pos : m.start()])
            out.append(linker.link_plain_html(chunk, seen) if (linker and allow_links) else chunk)
        tok = m.group(0)
        if tok.startswith("**`") and tok.endswith("`**") and "`" not in tok[3:-3]:
            out.append(f"<strong><code>{html_mod.escape(tok[3:-3])}</code></strong>")
        elif tok.startswith("**") and tok.endswith("**"):
            inner = render_inline_html(tok[2:-2], linker, seen, allow_links=allow_links)
            out.append(f"<strong>{inner}</strong>")
        elif tok.startswith("`") and tok.endswith("`"):
            out.append(f"<code>{html_mod.escape(tok[1:-1])}</code>")
        elif tok.startswith("*") and tok.endswith("*"):
            inner = render_inline_html(tok[1:-1], linker, seen, allow_links=allow_links)
            out.append(f"<em>{inner}</em>")
        elif tok.startswith("["):
            lm = re.match(r"\[([^\]]+)\]\(([^)]+)\)", tok)
            if lm:
                lbl = html_mod.escape(lm.group(1))
                href = html_mod.escape(lm.group(2), quote=True)
                ext = ' target="_blank" rel="noopener"' if href.startswith("http") else ""
                out.append(f'<a href="{href}"{ext}>{lbl}</a>')
            else:
                out.append(html_mod.escape(tok))
        pos = m.end()
    if pos < len(text):
        chunk = html_mod.escape(text[pos:])
        out.append(linker.link_plain_html(chunk, seen) if (linker and allow_links) else chunk)
    return "".join(out)


def diagram_markdown_fallback(name: str) -> str:
    """Plain-text summary substituted for :::diagram directives in .md twins."""
    if name == "beam-pipeline":
        return (
            "```text\n"
            "Hold Trigger (1 tick every 1/FR s)\n"
            "  -> Advance target ramp clock (+1/FR s), roll integer multishot M\n"
            "  -> Merge M beams into 1 tick:\n"
            "       * Direct damage  x M x Ramp\n"
            "       * Status chance  x M  (can proc >1 stack/tick)\n"
            "       * Crit chance    x 1  (single crit roll for the tick)\n"
            "       * DoT base       x M x Ramp  --> Expected DoT scales as M^2\n"
            "```"
        )
    if name == "beam-ramp-curve":
        return (
            "```text\n"
            "Ramp Multiplier (e.g. Torid Incarnon: 20% floor, 8 FR, 0.6s rise, 0.8s hold, 1.2s decay)\n"
            "100% |                .--------- (0.8s grace hold) -------.\n"
            "     |             .*                                      \\\n"
            "     |          .*                                          \\  warm restart if\n"
            " 37% |        *  <-- Tick 1 pre-advances 1/FR                \\ fire resumes\n"
            " 20% | . . . . . . . . . . . . . . . . . . . . . . . . . . . .\\ . . floor\n"
            "  0% +--------+-------+---------------------------------------+-----> Time\n"
            "     0s    0.125s   0.625s (full)                        +0.8s  +2.0s (cold)\n"
            "```"
        )
    if name == "mag-elec-pool":
        return (
            "```text\n"
            "Weapon Electricity Proc --> Snapshot Stack Seed S(i)\n"
            "                                |\n"
            "Magnetic Break (N stacks)       v\n"
            "  -> Stage 1: Packet = Q / (1 + max(W,0)*V) * S * A * F   (body hit)\n"
            "  -> Stage 2: Forced 1-stack Electricity (S^2 double-dip, body landing)\n"
            "                                |\n"
            "                                v\n"
            "Target's Single Electricity Pool (1 tick/s, independent 6s timers, no refresh)\n"
            "  -> 3m Tesla Arc = 0.5 * sum(S_i) * (1 + Elec%) * F * L_latest\n"
            "     (Latest stack's hit part anchors L & headshot-kill credit for the whole pool)\n"
            "```"
        )
    if name == "mag-w-tiers":
        return (
            "```text\n"
            "Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)\n"
            "  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex\n"
            "  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron\n"
            "  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron\n"
            "  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor\n"
            "  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius\n"
            "```"
        )
    if name == "extra-hit-ladder":
        return (
            "```text\n"
            "Weapon Hit (F^1, Crit, Part)\n"
            "  |-- Killing blow --> Stops (no Extra Hit)\n"
            "  |-- Target survives --> Extra Hit (F^2, inherits Crit, no re-roll)\n"
            "        * Toxic Lash     -> rebuilds bracket from weapon HIDDEN IPS (271 mismatched modes)\n"
            "        * Xata's Whisper -> reads PROJECTILE direct panel + 2x weakpoint + triggers off Blast\n"
            "        * Elemental Ammo -> copies landed quantized hit directly (1 shared slot: Max > Med > Low)\n"
            "        --> Forced Status DoT uses Extra Hit as Modded Base (all elements enter base + F^3)\n"
            "```"
        )
    if name == "melee-snapshots":
        return (
            "```text\n"
            "Melee Swing (Stance / Heavy / Follow-Through)\n"
            "  |-- Snapshot #1 (Pre-Step1: 0% CO, no Faction, unrolled Crit)\n"
            "  |     --> Melee Duplicate (Tier-1 yellow crit only): 0% CO, F^1 hit / F^2 DoT, fresh crit/status\n"
            "  v\n"
            "Step 1: Apply CO + Faction F1 + Weakpoint + Crit Roll\n"
            "  |-- Snapshot #2 (Post-Step1: carries V1 CO, F1, V1 Weakpoint, Crit)\n"
            "        --> Melee Influence (20m on Elec proc): F1*F2 direct / F1*F2^2 DoT (F^3 same faction)\n"
            "            (0%-share forced elemental procs deal 0 direct, yet full-base DoT)\n"
            "```"
        )
    if name == "multishot-split":
        return (
            "```text\n"
            "Trigger Pull  (Base B, Modded M = B * (1 + MS))\n"
            "  |-- 1. Asymmetric MultiShotProjectileType (4 weapons / 5 forms)\n"
            "  |      * Pellets 1..B     -> projectileType          (Latron Prime 140 rad 44%/3.4x | Tenet Detron 26 18%/2.0x)\n"
            "  |      * Pellets (B+1)..N -> MultiShotProjectileType (Latron Base  80 rad 32%/3.0x  | Base Detron  40 4%/1.5x)\n"
            "  |-- 2. Multishot -> Damage (Arbucep, Vondar): fixed 6 projectiles, exact (1 + MS) dmg & DoT base, 1x SC\n"
            "  |-- 3. No-Multishot AoE (17 hitscan AoE + 5 thrown/alt): direct M*x, explosion fixed 1x per pull\n"
            "  |-- 4. Unscaled Center Beam (Phantasma, Phage): 1 + (B - 1) * (1 + MS)\n"
            "  |-- 5. Single Orb / Cap (Grimoire: 1 orb -> floor(3 * M) chain bodies | Stug: overflow discarded)\n"
            "  |-- 6. Merged Beam (Beam Weapons): same-target M^2 DoT, 31 terminal spheres locked at 1x\n"
            "```"
        )
    return ""


def wrap_figure(name: str, svg_body: str, cap: str, lang: str) -> str:
    save_lbl = html_mod.escape(ui_t(lang, "save_png"))
    return (
        f'<figure class="mech-figure" data-diagram="{html_mod.escape(name)}">'
        f'<div class="mf-tools"><button type="button" class="mf-save" data-save-svg="{html_mod.escape(name)}">↓ {save_lbl}</button></div>'
        f'{svg_body}<figcaption>{html_mod.escape(cap)}</figcaption></figure>'
    )


def render_diagram_svg(name: str, lang: str) -> str:
    """Return a responsive, theme-aware inline SVG figure for a named diagram."""
    if name == "beam-pipeline":
        cap = (
            "单跳射线结算流程：M 条射线先合并再判触发，使触发层数与异常基底同乘 M（净缩放 M²）。"
            if lang == "zh"
            else "Single-tick beam pipeline: M beams merge before status rolls, multiplying both proc rate and DoT base by M (net M²)."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 220" role="img" aria-label="Beam single-tick damage and multishot resolution pipeline">
  <defs>
    <marker id="bp-arr" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--muted)"/>
    </marker>
    <marker id="bp-arr-gold" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--gold)"/>
    </marker>
  </defs>
  <rect x="8" y="68" width="132" height="84" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="74" y="96" text-anchor="middle" fill="var(--muted)" font-size="10" font-weight="700" letter-spacing="0.06em">1 · TICK CLOCK</text>
  <text x="74" y="116" text-anchor="middle" fill="var(--text)" font-size="13" font-weight="700">Hold Trigger</text>
  <text x="74" y="135" text-anchor="middle" fill="var(--text-2)" font-size="11">1 tick / (1 ÷ FR)</text>

  <line x1="140" y1="110" x2="170" y2="110" stroke="var(--muted)" stroke-width="1.5" marker-end="url(#bp-arr)"/>

  <rect x="172" y="68" width="150" height="84" rx="8" fill="var(--surface)" stroke="var(--accent)" stroke-width="1.4"/>
  <text x="247" y="96" text-anchor="middle" fill="var(--accent)" font-size="10" font-weight="700" letter-spacing="0.06em">2 · MERGE M BEAMS</text>
  <text x="247" y="116" text-anchor="middle" fill="var(--text)" font-size="13" font-weight="700">1 Combined Tick</text>
  <text x="247" y="135" text-anchor="middle" fill="var(--text-2)" font-size="11">Advance ramp + roll M</text>

  <path d="M 322 110 C 344 110 344 42 366 42" fill="none" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#bp-arr)"/>
  <line x1="322" y1="110" x2="366" y2="110" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#bp-arr)"/>
  <path d="M 322 110 C 344 110 344 178 366 178" fill="none" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#bp-arr)"/>

  <rect x="368" y="14" width="192" height="54" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="382" y="36" fill="var(--text)" font-size="12.5" font-weight="700">Direct Hit &amp; DoT Base</text>
  <text x="382" y="54" fill="var(--accent)" font-size="11.5" font-weight="600">× M × Ramp Multiplier</text>

  <rect x="368" y="83" width="192" height="54" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="382" y="105" fill="var(--text)" font-size="12.5" font-weight="700">Status Chance</text>
  <text x="382" y="123" fill="var(--accent)" font-size="11.5" font-weight="600">× M (&gt;100% = multi-proc)</text>

  <rect x="368" y="152" width="192" height="54" rx="8" fill="var(--surface)" stroke="var(--line)" stroke-dasharray="4 3"/>
  <text x="382" y="174" fill="var(--text)" font-size="12.5" font-weight="700">Critical Chance</text>
  <text x="382" y="192" fill="var(--text-2)" font-size="11.5">1× only (1 roll per tick)</text>

  <path d="M 560 42 C 584 42 584 74 606 74" fill="none" stroke="var(--gold)" stroke-width="1.6" marker-end="url(#bp-arr-gold)"/>
  <path d="M 560 110 C 584 110 584 86 606 86" fill="none" stroke="var(--gold)" stroke-width="1.6" marker-end="url(#bp-arr-gold)"/>

  <rect x="608" y="34" width="144" height="92" rx="10" fill="var(--panel2)" stroke="var(--gold)" stroke-width="1.6"/>
  <text x="680" y="60" text-anchor="middle" fill="var(--gold)" font-size="10.5" font-weight="700" letter-spacing="0.06em">DOT SCALING</text>
  <text x="680" y="88" text-anchor="middle" fill="var(--gold)" font-size="24" font-weight="800">M²</text>
  <text x="680" y="108" text-anchor="middle" fill="var(--text-2)" font-size="10.5">Procs (×M) × Base (×M)</text>
</svg>""", cap, lang)

    if name == "beam-ramp-curve":
        cap = (
            "按目标独立运行的 5 阶段预热曲线（以托里德灵化 20% 下限、8 射速、0.6s 预热、0.8s 保持、1.2s 衰减为例）。"
            if lang == "zh"
            else "5-stage per-target ramp-up lifecycle (illustrated with Torid Incarnon: 20% floor, 8 FR, 0.6 s rise, 0.8 s grace hold, 1.2 s decay)."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 258" role="img" aria-label="Five-stage beam damage ramp-up, grace hold, decay, and warm restart curve">
  <!-- Plot area: x=62..724, y=28..208 (100% at y=36, 0% at y=206 -> 1.7px per %) -->
  <!-- Stage shaded bands -->
  <rect x="62" y="30" width="148" height="176" fill="var(--accent)" opacity="0.07"/>
  <rect x="210" y="30" width="210" height="176" fill="var(--good)" opacity="0.07"/>
  <rect x="420" y="30" width="262" height="176" fill="var(--gold)" opacity="0.07"/>

  <!-- Gridlines -->
  <line x1="62" y1="36" x2="724" y2="36" stroke="var(--line)" stroke-dasharray="3 3"/>
  <line x1="62" y1="121" x2="724" y2="121" stroke="var(--line)" stroke-dasharray="3 3"/>
  <line x1="62" y1="172" x2="724" y2="172" stroke="var(--muted)" stroke-dasharray="4 4" opacity="0.65"/>
  <!-- Axes -->
  <line x1="62" y1="24" x2="62" y2="206" stroke="var(--line)" stroke-width="1.4"/>
  <line x1="62" y1="206" x2="730" y2="206" stroke="var(--line)" stroke-width="1.4"/>

  <!-- Y labels -->
  <text x="54" y="40" text-anchor="end" fill="var(--text-2)" font-size="11" font-weight="600">100%</text>
  <text x="54" y="125" text-anchor="end" fill="var(--muted)" font-size="10.5">50%</text>
  <text x="54" y="176" text-anchor="end" fill="var(--gold)" font-size="10.5" font-weight="600">20%</text>
  <text x="54" y="210" text-anchor="end" fill="var(--muted)" font-size="10.5">0%</text>

  <!-- Stage top labels -->
  <text x="136" y="22" text-anchor="middle" fill="var(--accent)" font-size="10.5" font-weight="700">1–2 · PRE-ADVANCE &amp; CLIMB</text>
  <text x="315" y="22" text-anchor="middle" fill="var(--good-text)" font-size="10.5" font-weight="700">3 · GRACE HOLD (0.8s)</text>
  <text x="551" y="22" text-anchor="middle" fill="var(--gold)" font-size="10.5" font-weight="700">4 · LINEAR DECAY (1.2s)</text>

  <!-- Main ramp curve:
       Cold floor (62, 172) -> Tick 1 jump (92, 143.6) -> Tick 2 (121, 115.4) -> Tick 3 (151, 87) -> Tick 4 (180, 58.6) -> Tick 5 full (210, 36)
       Hold at 100% (210, 36) -> (420, 36)
       Decay from 100% (420, 36) -> floor 20% (682, 172) -->
  <line x1="62" y1="172" x2="92" y2="143.6" stroke="var(--accent)" stroke-width="2" stroke-dasharray="3 3"/>
  <polyline points="92,143.6 121,115.4 151,87 180,58.6 210,36" fill="none" stroke="var(--accent)" stroke-width="2.6"/>
  <line x1="210" y1="36" x2="420" y2="36" stroke="var(--good)" stroke-width="2.8"/>
  <line x1="420" y1="36" x2="682" y2="172" stroke="var(--gold)" stroke-width="2.6"/>
  <line x1="682" y1="172" x2="724" y2="172" stroke="var(--muted)" stroke-width="1.8" stroke-dasharray="4 3"/>

  <!-- Warm restart dashed branch from mid-decay (551, 104) back up to (610, 36) -->
  <path d="M 551 104 L 580 70 L 610 36" fill="none" stroke="var(--accent)" stroke-width="2" stroke-dasharray="5 3"/>
  <circle cx="551" cy="104" r="4.5" fill="var(--accent)" stroke="var(--surface)" stroke-width="1.5"/>
  <text x="606" y="74" fill="var(--accent)" font-size="11" font-weight="700">Warm Restart</text>
  <text x="606" y="88" fill="var(--text-2)" font-size="10">Resumes mid-ramp</text>

  <!-- Tick points -->
  <circle cx="92" cy="143.6" r="4.5" fill="var(--accent)" stroke="var(--surface)" stroke-width="1.5"/>
  <circle cx="121" cy="115.4" r="3" fill="var(--accent)"/>
  <circle cx="151" cy="87" r="3" fill="var(--accent)"/>
  <circle cx="180" cy="58.6" r="3" fill="var(--accent)"/>
  <circle cx="210" cy="36" r="4.5" fill="var(--good)" stroke="var(--surface)" stroke-width="1.5"/>
  <circle cx="420" cy="36" r="4" fill="var(--gold)" stroke="var(--surface)" stroke-width="1.5"/>
  <circle cx="682" cy="172" r="4" fill="var(--muted)" stroke="var(--surface)" stroke-width="1.5"/>

  <!-- Callouts -->
  <text x="102" y="156" fill="var(--text)" font-size="11" font-weight="700">Tick 1: 36.7%</text>
  <text x="102" y="169" fill="var(--text-2)" font-size="10">Pre-advances 1/FR</text>

  <text x="315" y="56" text-anchor="middle" fill="var(--text)" font-size="11" font-weight="600">0% decay while idle ≤ 0.8s</text>
  <text x="315" y="70" text-anchor="middle" fill="var(--text-2)" font-size="10">e.g. 0.5s reload stays at 100%</text>

  <text x="682" y="191" text-anchor="middle" fill="var(--muted)" font-size="10.5" font-weight="600">Cold Reset</text>

  <!-- X axis markers -->
  <text x="62" y="224" text-anchor="middle" fill="var(--muted)" font-size="10.5">0s</text>
  <text x="92" y="224" text-anchor="middle" fill="var(--accent)" font-size="10.5" font-weight="600">0.125s</text>
  <text x="210" y="224" text-anchor="middle" fill="var(--good-text)" font-size="10.5" font-weight="600">0.625s (Full)</text>
  <text x="420" y="224" text-anchor="middle" fill="var(--gold)" font-size="10.5" font-weight="600">+0.8s idle</text>
  <text x="682" y="224" text-anchor="middle" fill="var(--muted)" font-size="10.5">+2.0s idle</text>
  <text x="396" y="246" text-anchor="middle" fill="var(--muted)" font-size="10.5">Time (independent clock per enemy · death destroys the clock)</text>
</svg>""", cap, lang)

    if name == "mag-elec-pool":
        cap = (
            "磁力破防强挂的身体电击（S²）直接汇入目标的同一个电击合并池。"
            if lang == "zh"
            else "Magnetic breaks inject a forced body-anchored Electricity proc (S²) straight into the target's shared Electricity pool."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 232" role="img" aria-label="Magnetic break two-stage pipeline merging into the shared Electricity pool">
  <defs>
    <marker id="me-arr" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--muted)"/>
    </marker>
    <marker id="me-arr-gold" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--gold)"/>
    </marker>
  </defs>
  <!-- Top lane: Ordinary Electricity -->
  <rect x="8" y="14" width="186" height="62" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="20" y="34" fill="var(--accent)" font-size="10" font-weight="700" letter-spacing="0.06em">WEAPON PROC</text>
  <text x="20" y="52" fill="var(--text)" font-size="12.5" font-weight="700">Ordinary Electricity</text>
  <text x="20" y="67" fill="var(--text-2)" font-size="10.5">Snapshots seed S(i) + Hit Part</text>

  <!-- Bottom lane: Magnetic Break -->
  <rect x="8" y="114" width="186" height="96" rx="8" fill="var(--surface)" stroke="var(--gold)" stroke-width="1.4"/>
  <text x="20" y="134" fill="var(--gold)" font-size="10" font-weight="700" letter-spacing="0.06em">MAGNETIC BREAK (N STACKS)</text>
  <text x="20" y="152" fill="var(--text)" font-size="12.5" font-weight="700">Shield / Overguard Breaks</text>
  <text x="20" y="170" fill="var(--text-2)" font-size="10.5">Q = MaxPool × 0.5% × N</text>
  <text x="20" y="186" fill="var(--gold)" font-size="10.5" font-weight="600">Norm ÷ (1 + W·V) × S × A</text>
  <text x="20" y="201" fill="var(--muted)" font-size="10">All mods from breaking weapon</text>

  <!-- Magnetic Stage 1 & Stage 2 -->
  <line x1="194" y1="142" x2="226" y2="122" stroke="var(--gold)" stroke-width="1.4" marker-end="url(#me-arr-gold)"/>
  <line x1="194" y1="176" x2="226" y2="188" stroke="var(--gold)" stroke-width="1.4" marker-end="url(#me-arr-gold)"/>

  <rect x="228" y="92" width="170" height="58" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="240" y="112" fill="var(--text)" font-size="12" font-weight="700">Stage 1 · Break Packet</text>
  <text x="240" y="129" fill="var(--text-2)" font-size="10.5">1-shot Electric (1× S, Body)</text>
  <text x="240" y="142" fill="var(--muted)" font-size="10">Can cascade onto Shields</text>

  <rect x="228" y="160" width="170" height="58" rx="8" fill="var(--panel2)" stroke="var(--gold)" stroke-width="1.4"/>
  <text x="240" y="180" fill="var(--gold)" font-size="12" font-weight="700">Stage 2 · Forced Proc</text>
  <text x="240" y="197" fill="var(--text)" font-size="10.5" font-weight="600">2nd Status Dmg → S²</text>
  <text x="240" y="210" fill="var(--text-2)" font-size="10">Enters pool as Body hit</text>

  <!-- Convergence into Merged Pool -->
  <path d="M 194 45 L 430 45 C 446 45 446 88 456 88" fill="none" stroke="var(--muted)" stroke-width="1.5" marker-end="url(#me-arr)"/>
  <path d="M 398 189 C 428 189 428 122 456 122" fill="none" stroke="var(--gold)" stroke-width="1.6" marker-end="url(#me-arr-gold)"/>

  <rect x="458" y="56" width="150" height="96" rx="10" fill="var(--surface)" stroke="var(--accent)" stroke-width="1.5"/>
  <text x="533" y="79" text-anchor="middle" fill="var(--accent)" font-size="10" font-weight="700" letter-spacing="0.06em">SHARED POOL</text>
  <text x="533" y="99" text-anchor="middle" fill="var(--text)" font-size="13" font-weight="700">Electricity Pool</text>
  <text x="533" y="117" text-anchor="middle" fill="var(--text-2)" font-size="10.5">0s start · 1 tick/s</text>
  <text x="533" y="133" text-anchor="middle" fill="var(--text-2)" font-size="10.5">Independent 6s timers</text>
  <text x="533" y="146" text-anchor="middle" fill="var(--muted)" font-size="9.5">(no duration refresh)</text>

  <line x1="608" y1="104" x2="630" y2="104" stroke="var(--muted)" stroke-width="1.5" marker-end="url(#me-arr)"/>

  <rect x="632" y="56" width="120" height="96" rx="10" fill="var(--panel2)" stroke="var(--good)" stroke-width="1.4"/>
  <text x="692" y="79" text-anchor="middle" fill="var(--good-text)" font-size="10" font-weight="700" letter-spacing="0.05em">3 m TESLA ARC</text>
  <text x="692" y="102" text-anchor="middle" fill="var(--text)" font-size="14" font-weight="800">× L_latest</text>
  <text x="692" y="121" text-anchor="middle" fill="var(--text-2)" font-size="10">Latest stack sets</text>
  <text x="692" y="135" text-anchor="middle" fill="var(--text-2)" font-size="10">head vs body L</text>
</svg>""", cap, lang)

    if name == "mag-w-tiers":
        cap = (
            "武器原生弱点加成 W 位于分母：对常规人形（V=1, A=2），W=0 武器的磁力破防伤害正好是 W=1.0 武器的 2 倍。"
            if lang == "zh"
            else "Innate weapon weakpoint bonus W sits in the denominator: on standard humanoids (V=1, A=2), W=0 weapons deal exactly 2× the Magnetic break damage of W=1.0 weapons."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 206" role="img" aria-label="Five weapon W tiers showing inverse Magnetic break multiplier on humanoids">
  <text x="16" y="22" fill="var(--gold)" font-size="10.5" font-weight="700" letter-spacing="0.06em">HUMANOID MAGNETIC BREAK MULTIPLIER · 2 ÷ (1 + W)</text>
  <!-- Bar rows: x=104..444 (max 340px = 2.00x) -->
  <!-- W = 0.0: 340px -->
  <text x="16" y="54" fill="var(--text)" font-size="12" font-weight="700">W = 0.0</text>
  <rect x="84" y="38" width="330" height="22" rx="4" fill="var(--gold)" opacity="0.88"/>
  <text x="424" y="53" fill="var(--gold)" font-size="12" font-weight="800">2.00× Q</text>
  <text x="492" y="53" fill="var(--text-2)" font-size="11">All Melee · Kuva Nukor · Amprex · Ignis Wraith</text>

  <!-- W = 0.2: 275px -->
  <text x="16" y="88" fill="var(--text)" font-size="12" font-weight="700">W = 0.2</text>
  <rect x="84" y="72" width="275" height="22" rx="4" fill="var(--accent)" opacity="0.9"/>
  <text x="369" y="87" fill="var(--accent)" font-size="12" font-weight="700">1.67× Q</text>
  <text x="492" y="87" fill="var(--text-2)" font-size="11">Torid · Phantasma Prime · Tenet Cycron · Felarx</text>

  <!-- W = 0.4: 236px -->
  <text x="16" y="122" fill="var(--text)" font-size="12" font-weight="700">W = 0.4</text>
  <rect x="84" y="106" width="236" height="22" rx="4" fill="var(--accent)" opacity="0.72"/>
  <text x="330" y="121" fill="var(--text)" font-size="12" font-weight="700">1.43× Q</text>
  <text x="492" y="121" fill="var(--text-2)" font-size="11">Vectis / Vulkar / Snipetron (6 classic snipers)</text>

  <!-- W = 0.5: 220px -->
  <text x="16" y="156" fill="var(--text)" font-size="12" font-weight="700">W = 0.5</text>
  <rect x="84" y="140" width="220" height="22" rx="4" fill="var(--accent)" opacity="0.58"/>
  <text x="314" y="155" fill="var(--text)" font-size="12" font-weight="700">1.33× Q</text>
  <text x="492" y="155" fill="var(--text-2)" font-size="11">Laetum · Burston Prime · Phenmor · Latron Prime</text>

  <!-- W = 1.0: 165px -->
  <text x="16" y="190" fill="var(--text)" font-size="12" font-weight="700">W = 1.0</text>
  <rect x="84" y="174" width="165" height="22" rx="4" fill="var(--muted)" opacity="0.55"/>
  <text x="259" y="189" fill="var(--text-2)" font-size="12" font-weight="700">1.00× Q</text>
  <text x="492" y="189" fill="var(--text-2)" font-size="11">Lanka · Rubico Prime · Nataruk · Miter · Akarius</text>
</svg>""", cap, lang)

    if name == "extra-hit-ladder":
        cap = (
            "额外打击段管线：存活命中生成并行 F² 额外段，不同家族的括号读取源不同，并进一步喂给 F³ 持续异常。"
            if lang == "zh"
            else "Extra Hit pipeline: surviving hits spawn a parallel F² hit whose bracket source differs by family, feeding an F³ status DoT."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 236" role="img" aria-label="Extra Hit F1 to F2 to F3 ladder and three bracket sources">
  <defs>
    <marker id="eh-arr" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--muted)"/>
    </marker>
    <marker id="eh-arr-gold" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--gold)"/>
    </marker>
  </defs>
  <!-- Stage 1: Trigger Hit -->
  <rect x="8" y="64" width="146" height="88" rx="8" fill="var(--surface)" stroke="var(--accent)" stroke-width="1.4"/>
  <text x="81" y="88" text-anchor="middle" fill="var(--accent)" font-size="10" font-weight="700" letter-spacing="0.06em">TRIGGER HIT · F¹</text>
  <text x="81" y="108" text-anchor="middle" fill="var(--text)" font-size="13" font-weight="700">Weapon Strikes</text>
  <text x="81" y="126" text-anchor="middle" fill="var(--text-2)" font-size="10.5">Crit · Part · Elem · F¹</text>
  <text x="81" y="142" text-anchor="middle" fill="var(--muted)" font-size="9.5">Per pellet / tick / cleave</text>

  <!-- Killed gate -->
  <path d="M 81 152 L 81 184" fill="none" stroke="var(--critical)" stroke-width="1.4" stroke-dasharray="3 3"/>
  <rect x="14" y="186" width="134" height="36" rx="6" fill="var(--panel2)" stroke="var(--critical)" stroke-opacity="0.6"/>
  <text x="81" y="208" text-anchor="middle" fill="var(--critical)" font-size="11" font-weight="700">Killing blow → Stops</text>

  <!-- Surviving branches to 3 bracket families -->
  <path d="M 154 108 C 182 108 182 40 208 40" fill="none" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#eh-arr)"/>
  <line x1="154" y1="108" x2="208" y2="108" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#eh-arr)"/>
  <path d="M 154 108 C 182 108 182 176 208 176" fill="none" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#eh-arr)"/>

  <!-- 3 Families (F²) -->
  <rect x="210" y="12" width="336" height="56" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="224" y="33" fill="var(--good-text)" font-size="12" font-weight="700">Toxic Lash · F² (Forced Toxin · 1× Body)</text>
  <text x="224" y="52" fill="var(--text-2)" font-size="11">Rebuilds bracket from weapon HIDDEN IPS (271 modes)</text>

  <rect x="210" y="80" width="336" height="56" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="224" y="101" fill="var(--accent)" font-size="12" font-weight="700">Xata&#39;s Whisper · F² (Void · 2× Weakpoint)</text>
  <text x="224" y="120" fill="var(--text-2)" font-size="11">Reads PROJECTILE direct panel · triggers off Blast (F³)</text>

  <rect x="210" y="148" width="336" height="56" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="224" y="169" fill="var(--gold)" font-size="12" font-weight="700">Elemental Ammo · F² (6 Sources · 1 Shared Slot)</text>
  <text x="224" y="188" fill="var(--text-2)" font-size="11">Direct copy of landed 1/32-quantized hit (zero mismatch)</text>

  <!-- Convergence to F³ DoT -->
  <path d="M 546 40 C 574 40 574 96 596 96" fill="none" stroke="var(--gold)" stroke-width="1.5" marker-end="url(#eh-arr-gold)"/>
  <path d="M 546 176 C 574 176 574 120 596 120" fill="none" stroke="var(--gold)" stroke-width="1.5" marker-end="url(#eh-arr-gold)"/>

  <rect x="598" y="48" width="154" height="120" rx="10" fill="var(--panel2)" stroke="var(--gold)" stroke-width="1.6"/>
  <text x="675" y="72" text-anchor="middle" fill="var(--gold)" font-size="10" font-weight="700" letter-spacing="0.06em">FORCED DOT</text>
  <text x="675" y="104" text-anchor="middle" fill="var(--gold)" font-size="28" font-weight="800">F³</text>
  <text x="675" y="125" text-anchor="middle" fill="var(--text)" font-size="10.5" font-weight="600">Extra Hit = DoT Base</text>
  <text x="675" y="141" text-anchor="middle" fill="var(--text-2)" font-size="10">All elements enter base</text>
  <text x="675" y="155" text-anchor="middle" fill="var(--text-2)" font-size="10">Match elem double-dips</text>
</svg>""", cap, lang)

    if name == "melee-snapshots":
        cap = (
            "双快照近战赋能分化：近战·刃影重放异况前快照（0% 异况、F¹），近战·侵染向 20 米广播异况后主目标快照（直伤 F²、DoT F³）。"
            if lang == "zh"
            else "Two-snapshot melee arcane split: Melee Duplicate replays the Pre-CO snapshot (0% CO, F¹), while Melee Influence broadcasts the Post-CO primary hit to 20 m (F² direct, F³ DoT)."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 206" role="img" aria-label="Melee Duplicate pre-CO snapshot vs Melee Influence post-CO snapshot">
  <defs>
    <marker id="ms-arr" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--muted)"/>
    </marker>
    <marker id="ms-arr-gold" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--gold)"/>
    </marker>
  </defs>
  <!-- Swing input -->
  <rect x="8" y="64" width="132" height="76" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="74" y="88" text-anchor="middle" fill="var(--muted)" font-size="10" font-weight="700">MELEE SWING</text>
  <text x="74" y="108" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Base Packet</text>
  <text x="74" y="126" text-anchor="middle" fill="var(--text-2)" font-size="10">Stance · Heavy · FT</text>

  <line x1="140" y1="102" x2="174" y2="102" stroke="var(--muted)" stroke-width="1.5" marker-end="url(#ms-arr)"/>

  <!-- Snapshot 1 -->
  <rect x="176" y="64" width="152" height="76" rx="8" fill="var(--surface)" stroke="var(--accent)" stroke-width="1.4"/>
  <text x="252" y="86" text-anchor="middle" fill="var(--accent)" font-size="10" font-weight="700">SNAPSHOT #1 (PRE-CO)</text>
  <text x="252" y="105" text-anchor="middle" fill="var(--text)" font-size="12" font-weight="700">Before Step 1</text>
  <text x="252" y="123" text-anchor="middle" fill="var(--text-2)" font-size="10">0% CO · No Faction · Raw</text>

  <!-- Branch Up: Melee Duplicate -->
  <path d="M 328 82 C 362 82 362 44 406 44" fill="none" stroke="var(--accent)" stroke-width="1.5" marker-end="url(#ms-arr)"/>
  <rect x="408" y="12" width="344" height="68" rx="8" fill="var(--panel2)" stroke="var(--accent)" stroke-width="1.4"/>
  <text x="422" y="34" fill="var(--accent)" font-size="12.5" font-weight="700">Melee Duplicate (Exact Tier-1 Yellow Crit)</text>
  <text x="422" y="52" fill="var(--text)" font-size="11">0% Condition Overload · F¹ Direct / F² DoT · Fresh Crit &amp; Status</text>
  <text x="422" y="68" fill="var(--text-2)" font-size="10">Blocks Toxic Lash, Xata&#39;s Whisper &amp; Melee Influence</text>

  <!-- Step 1 + Snapshot 2 -> Melee Influence -->
  <path d="M 252 140 L 252 162 L 406 162" fill="none" stroke="var(--gold)" stroke-width="1.6" marker-end="url(#ms-arr-gold)"/>
  <text x="262" y="156" fill="var(--gold)" font-size="10" font-weight="700">Step 1: +CO +F₁ +Weakpoint +Crit → Snapshot #2</text>

  <rect x="408" y="114" width="344" height="78" rx="8" fill="var(--panel2)" stroke="var(--gold)" stroke-width="1.5"/>
  <text x="422" y="137" fill="var(--gold)" font-size="12.5" font-weight="700">Melee Influence (20 m Spread on Elec Window)</text>
  <text x="422" y="156" fill="var(--text)" font-size="11">Carries V₁ CO &amp; Headshot · F₁·F₂ Direct / F₁·F₂² DoT (F³)</text>
  <text x="422" y="174" fill="var(--text-2)" font-size="10">0%-share forced elemental procs deal 0 direct, yet full-base DoT</text>
</svg>""", cap, lang)

    if name == "multishot-split":
        cap = (
            "异构多重弹头与特殊多重分流：前 B 颗走主弹头，第 B+1 颗起切换 MultiShotProjectileType；其余 5 类则改写直伤、爆炸或连锁缩放。"
            if lang == "zh"
            else "Special multishot dispatch: pellets 1..B fire projectileType while pellets B+1..N swap to MultiShotProjectileType; five other classes alter damage, AoE, or chain scaling."
        )
        return wrap_figure(name, """<svg viewBox="0 0 760 256" role="img" aria-label="Special multishot dispatch across asymmetric projectiles, damage conversion, and 1x hitscan AoEs">
  <defs>
    <marker id="sm-arr" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--muted)"/>
    </marker>
    <marker id="sm-arr-gold" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--gold)"/>
    </marker>
    <marker id="sm-arr-crit" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 1 L 8 5 L 0 9 z" fill="var(--critical)"/>
    </marker>
  </defs>
  <!-- Left: Trigger Pull -->
  <rect x="8" y="84" width="144" height="88" rx="8" fill="var(--surface)" stroke="var(--accent)" stroke-width="1.4"/>
  <text x="80" y="106" text-anchor="middle" fill="var(--accent)" font-size="10" font-weight="700" letter-spacing="0.06em">TRIGGER PULL</text>
  <text x="80" y="126" text-anchor="middle" fill="var(--text)" font-size="13" font-weight="700">M = B × (1 + MS)</text>
  <text x="80" y="144" text-anchor="middle" fill="var(--text-2)" font-size="10.5">Own: 1..B pellets</text>
  <text x="80" y="160" text-anchor="middle" fill="var(--muted)" font-size="10">Extra: (B+1)..N pellets</text>

  <!-- Branches -->
  <path d="M 152 108 C 180 108 180 42 210 42" fill="none" stroke="var(--critical)" stroke-width="1.5" marker-end="url(#sm-arr-crit)"/>
  <line x1="152" y1="128" x2="210" y2="128" stroke="var(--gold)" stroke-width="1.5" marker-end="url(#sm-arr-gold)"/>
  <path d="M 152 148 C 180 148 180 212 210 212" fill="none" stroke="var(--muted)" stroke-width="1.4" marker-end="url(#sm-arr)"/>

  <!-- Branch 1: Asymmetric MultiShotProjectileType -->
  <rect x="212" y="10" width="540" height="72" rx="8" fill="var(--surface)" stroke="var(--critical)" stroke-width="1.3"/>
  <text x="226" y="30" fill="var(--critical)" font-size="11.5" font-weight="700">1 · ASYMMETRIC MultiShotProjectileType (4 Weapons / 5 Forms · 23 VFX-Only Clones Identical)</text>
  <text x="226" y="49" fill="var(--text)" font-size="11">Pellets 1..B: projectileType  →  Latron Prime (140 rad · 44%/3.4×) · Tenet Detron (26 · 18%/2.0×)</text>
  <text x="226" y="67" fill="var(--text-2)" font-size="11">Pellets B+1..N: MS asset  →  Latron Base (80 rad · 32%/3.0×) · Detron (40 · 4%/1.5×) · Kuva Grattler AW (+48.8%)</text>

  <!-- Branch 2: Damage Conversion & 1x AoE -->
  <rect x="212" y="94" width="262" height="68" rx="8" fill="var(--panel2)" stroke="var(--gold)" stroke-width="1.3"/>
  <text x="226" y="114" fill="var(--gold)" font-size="11.5" font-weight="700">2 · Multishot → Damage (2 Guns)</text>
  <text x="226" y="133" fill="var(--text)" font-size="11">Arbucep · Vondar (fixed 6 shots)</text>
  <text x="226" y="150" fill="var(--text-2)" font-size="10.5">Exact (1+MS) dmg &amp; DoT · 1× SC</text>

  <rect x="486" y="94" width="266" height="68" rx="8" fill="var(--panel2)" stroke="var(--accent)" stroke-width="1.3"/>
  <text x="500" y="114" fill="var(--accent)" font-size="11.5" font-weight="700">3 · No-Multishot AoE (17 + 5)</text>
  <text x="500" y="133" fill="var(--text)" font-size="11">Braton/Burston/Zylok · Trumna · Opticor</text>
  <text x="500" y="150" fill="var(--text-2)" font-size="10.5">Direct M× · Radial fixed 1× per pull</text>

  <!-- Branch 3: Non-proportional + Beam -->
  <rect x="212" y="176" width="262" height="68" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="226" y="196" fill="var(--good-text)" font-size="11.5" font-weight="700">4 · Center Beam &amp; Single Orb</text>
  <text x="226" y="215" fill="var(--text)" font-size="11">Phantasma/Phage: 1 + (B-1)(1+MS)</text>
  <text x="226" y="232" fill="var(--text-2)" font-size="10.5">Grimoire: 1 orb → floor(3×M) bodies</text>

  <rect x="486" y="176" width="266" height="68" rx="8" fill="var(--surface)" stroke="var(--line)"/>
  <text x="500" y="196" fill="var(--text)" font-size="11.5" font-weight="700">5 · Merged Beams &amp; Runtime Laws</text>
  <text x="500" y="215" fill="var(--text)" font-size="11">Beams: M² DoT · 31 spheres locked 1×</text>
  <text x="500" y="232" fill="var(--text-2)" font-size="10.5">Corpse swallows shot · PT re-rolls</text>
</svg>""", cap, lang)

    return ""


def render_mermaid_as_flow(block_lines: list[str]) -> str:
    """Turn simple Mermaid flowchart lines into semantic HTML steps (zero JS)."""
    nodes: dict[str, str] = {}
    edges: list[tuple[str, str, str]] = []
    node_re = re.compile(r'([A-Za-z0-9_]+)\["([^"]+)"\]')
    edge_re = re.compile(r'([A-Za-z0-9_]+)(?:\["[^"]+"\])?\s*-->(?:\|"([^"]+)"\|)?\s*([A-Za-z0-9_]+)')
    for raw in block_lines:
        ln = raw.strip()
        if not ln or ln.startswith("flowchart") or ln.startswith("graph"):
            continue
        for nm in node_re.finditer(ln):
            nodes[nm.group(1)] = nm.group(2).replace("<br/>", " · ").replace("<br>", " · ")
        em = edge_re.search(ln)
        if em:
            lbl = (em.group(2) or "").replace("<br/>", " · ").replace("<br>", " · ")
            edges.append((em.group(1), lbl, em.group(3)))
    if not nodes:
        code = html_mod.escape("\n".join(block_lines))
        return f'<pre class="mech-formula"><code>{code}</code></pre>'

    items = []
    for nid, label in nodes.items():
        outs = [f"{('[' + lbl + '] ' if lbl else '')}→ {nodes.get(dst, dst)}" for src, lbl, dst in edges if src == nid]
        arrow_html = (
            '<div class="mf-next">' + " &nbsp;·&nbsp; ".join(html_mod.escape(x) for x in outs) + "</div>"
            if outs
            else ""
        )
        items.append(
            f'<li class="mf-node"><div class="mf-label">{html_mod.escape(label)}</div>{arrow_html}</li>'
        )
    return '<ol class="mech-flow">' + "".join(items) + "</ol>"


def link_markdown_body(md_text: str, linker: WeaponLinker, site_url: str) -> str:
    """Auto-link weapon names inside markdown prose/tables while preserving code and links."""
    lines = md_text.splitlines()
    out: list[str] = []
    in_fence = False
    in_infobox = False
    for line in lines:
        s = line.strip()
        if s.startswith("```"):
            in_fence = not in_fence
            out.append(line)
            continue
        if not in_fence and s.startswith(":::"):
            rest = s[3:].strip()
            if rest == "":
                in_infobox = False
                out.append("")
                continue
            if rest.startswith("diagram "):
                fb = diagram_markdown_fallback(rest.split(None, 1)[1].strip())
                if fb:
                    out.append(fb)
                continue
            if rest.startswith("widget"):
                continue
            if rest == "infobox":
                in_infobox = True
                continue
            if rest.startswith("example "):
                title = rest[len("example "):].strip()
                if title.startswith("open "):
                    title = title[5:].strip()
                out.append(f"#### {title}")
                out.append("")
                continue
        if not in_fence and in_infobox and "|" in s and not s.startswith("|"):
            k, v = [p.strip() for p in s.split("|", 1)]
            out.append(f"- **{k}**: {linker.link_plain_md(v, site_url)}")
            continue
        if in_fence or s.startswith("> **Author") or s.startswith("> **整理与署名"):
            out.append(line)
            continue
        if s.startswith("#"):
            out.append(re.sub(r"\s*\{#[a-z0-9-]+\}\s*$", "", line))
            continue
        # Link only outside inline code spans and existing markdown links.
        parts = re.split(r"(`[^`]+`|\[[^\]]+\]\([^)]+\))", line)
        rebuilt = []
        for part in parts:
            if not part or part.startswith("`") or (part.startswith("[") and "](" in part):
                rebuilt.append(part)
            else:
                rebuilt.append(linker.link_plain_md(part, site_url))
        out.append("".join(rebuilt))
    return "\n".join(out).rstrip() + "\n"


def render_markdown_html(
    md_text: str,
    linker: WeaponLinker,
    widget_html: str = "",
    widget_anchor: str = "",
    lang: str = "en",
    collect_toc: bool = True,
    used_ids: set[str] | None = None,
    seen_weapons: dict[str, tuple[str, str]] | None = None,
) -> tuple[str, list[tuple[int, str, str]], dict[str, tuple[str, str]]]:
    """Convert article markdown into HTML, TOC entries, and referenced weapons."""
    lines = md_text.splitlines()
    out: list[str] = []
    toc: list[tuple[int, str, str]] = []
    if seen_weapons is None:
        seen_weapons = {}
    if used_ids is None:
        used_ids = set()
    widget_inserted = False
    i, n = 0, len(lines)
    sec_counter = 0

    def render_cell(txt: str, allow_links: bool = True) -> str:
        subs = [s.strip() for s in re.split(r"<br\s*/?>", txt)]
        return "<br>".join(render_inline_html(s, linker, seen_weapons, allow_links=allow_links) for s in subs)

    has_explicit_widget = any(ln.strip().startswith(":::widget") for ln in lines)
    while i < n:
        line = lines[i]
        s = line.strip()
        if not s:
            i += 1
            continue
        if s == "---":
            out.append("<hr>")
            i += 1
            continue
        if s.startswith(":::"):
            directive = s[3:].strip()
            if directive.startswith("diagram "):
                dname = directive.split(None, 1)[1].strip()
                svg = render_diagram_svg(dname, lang)
                if svg:
                    out.append(svg)
                i += 1
                continue
            if directive.startswith("widget"):
                if widget_html and not widget_inserted:
                    out.append(widget_html)
                    widget_inserted = True
                i += 1
                continue
            if directive == "infobox":
                rows_ib: list[tuple[str, str]] = []
                i += 1
                while i < n and lines[i].strip() != ":::":
                    ln = lines[i].strip()
                    if "|" in ln:
                        k, v = [p.strip() for p in ln.split("|", 1)]
                        rows_ib.append((k, v))
                    i += 1
                i += 1
                if rows_ib:
                    cells = "".join(
                        f'<div class="mi-item"><dt>{html_mod.escape(k)}</dt>'
                        f'<dd>{render_inline_html(v, linker, seen_weapons)}</dd></div>'
                        for k, v in rows_ib
                    )
                    lbl_ib = ui_t(lang, "infobox")
                    out.append(
                        f'<aside class="mech-infobox"><div class="mi-head"><span>{html_mod.escape(lbl_ib)}</span></div>'
                        f'<dl class="mi-grid">{cells}</dl></aside>'
                    )
                continue
            if directive.startswith("example "):
                rest = directive[len("example "):].strip()
                is_open = False
                if rest.startswith("open "):
                    is_open = True
                    rest = rest[5:].strip()
                inner_lines: list[str] = []
                i += 1
                while i < n and lines[i].strip() != ":::":
                    inner_lines.append(lines[i])
                    i += 1
                i += 1
                inner_html, _, _ = render_markdown_html(
                    "\n".join(inner_lines),
                    linker,
                    lang=lang,
                    collect_toc=False,
                    used_ids=used_ids,
                    seen_weapons=seen_weapons,
                )
                open_attr = " open" if is_open else ""
                summary_html = render_inline_html(rest, None, seen_weapons, allow_links=False)
                out.append(
                    f'<details class="mech-example"{open_attr}><summary>{summary_html}</summary>'
                    f'<div class="mech-example-body">{inner_html}</div></details>'
                )
                continue
            i += 1
            continue
        if s.startswith("```"):
            lang_fence = s[3:].strip().lower()
            block: list[str] = []
            i += 1
            while i < n and not lines[i].strip().startswith("```"):
                block.append(lines[i])
                i += 1
            i += 1
            if lang_fence == "mermaid":
                out.append(render_mermaid_as_flow(block))
            else:
                out.append(f'<pre class="mech-formula"><code>{html_mod.escape(chr(10).join(block))}</code></pre>')
            continue
        if s.startswith("|") and i + 1 < n and lines[i + 1].strip().startswith("|"):
            tbl_lines: list[str] = []
            while i < n and lines[i].strip().startswith("|"):
                tbl_lines.append(lines[i])
                i += 1
            rows, aligns = [], []
            for idx, ln in enumerate(tbl_lines):
                cells = [c.strip() for c in ln.strip().strip("|").split("|")]
                if idx == 1 and all(re.match(r"^:?-{2,}:?$", c) for c in cells):
                    for c in cells:
                        if c.startswith(":") and c.endswith(":"):
                            aligns.append("center")
                        elif c.endswith(":"):
                            aligns.append("right")
                        else:
                            aligns.append("left")
                    continue
                rows.append(cells)
            if rows:
                thead = "<tr>" + "".join(
                    f'<th style="text-align:{aligns[ci] if ci < len(aligns) else "left"}">'
                    f"{render_cell(c, allow_links=False)}</th>"
                    for ci, c in enumerate(rows[0])
                ) + "</tr>"
                body_rows = []
                for r in rows[1:]:
                    tds = "".join(
                        f'<td style="text-align:{aligns[ci] if ci < len(aligns) else "left"}">'
                        f"{render_cell(c, allow_links=True)}</td>"
                        for ci, c in enumerate(r)
                    )
                    body_rows.append(f"<tr>{tds}</tr>")
                out.append(
                    f'<div class="mech-table-wrap"><table class="mech-table"><thead>{thead}</thead>'
                    f'<tbody>{"".join(body_rows)}</tbody></table></div>'
                )
            continue
        if s.startswith(">"):
            bq: list[str] = []
            while i < n and lines[i].strip().startswith(">"):
                bq.append(re.sub(r"^>\s?", "", lines[i].strip()))
                i += 1
            # Skip redundant attribution header already shown in page chrome.
            joined = "\n".join(bq)
            if joined.startswith("**整理与署名**") or joined.startswith("**Author & Attribution**"):
                continue
            cm = re.match(r"^\[!(TLDR|BUILD|MYTH|NOTE)\]\s*(.*)$", bq[0].strip()) if bq else None
            if cm:
                ckind = cm.group(1)
                ctitle = cm.group(2).strip()
                cbody = [ln for ln in bq[1:] if ln.strip() != ""]
                if ckind == "MYTH":
                    myth_txt, real_txt = "", ""
                    for ln in cbody:
                        if ln.startswith("**Myth**:") or ln.startswith("Myth:"):
                            myth_txt = re.sub(r"^(?:\*\*Myth\*\*|Myth):\s*", "", ln)
                        elif ln.startswith("**Reality**:") or ln.startswith("Reality:"):
                            real_txt = re.sub(r"^(?:\*\*Reality\*\*|Reality):\s*", "", ln)
                        elif real_txt:
                            real_txt += " " + ln
                        elif myth_txt:
                            myth_txt += " " + ln
                    if myth_txt and real_txt:
                        m_lbl = html_mod.escape(ui_t(lang, "myth"))
                        r_lbl = html_mod.escape(ui_t(lang, "reality"))
                        out.append(
                            '<div class="mech-myth">'
                            f'<div class="mm-row mm-bad"><span class="mm-tag">{m_lbl}</span><div>{render_inline_html(myth_txt, linker, seen_weapons)}</div></div>'
                            f'<div class="mm-row mm-ok"><span class="mm-tag">{r_lbl}</span><div>{render_inline_html(real_txt, linker, seen_weapons)}</div></div>'
                            '</div>'
                        )
                        continue
                defaults = {
                    "TLDR": ui_t(lang, "tldr"),
                    "BUILD": ui_t(lang, "build"),
                    "NOTE": ui_t(lang, "note"),
                    "MYTH": ui_t(lang, "myth"),
                }
                heading_lbl = ctitle or defaults[ckind]
                inner_html, _, _ = render_markdown_html(
                    "\n".join(bq[1:]),
                    linker,
                    lang=lang,
                    collect_toc=False,
                    used_ids=used_ids,
                    seen_weapons=seen_weapons,
                )
                cls = f"mech-callout mech-{ckind.lower()}"
                out.append(
                    f'<section class="{cls}"><div class="mc-title">{html_mod.escape(heading_lbl)}</div>'
                    f'<div class="mc-body">{inner_html}</div></section>'
                )
                continue
            inner_html = "<br>".join(
                render_inline_html(ln, linker, seen_weapons, allow_links=True) for ln in bq if ln
            )
            out.append(f'<blockquote class="mech-note">{inner_html}</blockquote>')
            continue
        hm = re.match(r"^(#{1,4})\s+(.*)$", s)
        if hm:
            lvl = len(hm.group(1))
            raw_title = hm.group(2).strip()
            if lvl == 1:
                i += 1
                continue
            sec_counter += 1
            hid = slugify_heading(raw_title, used_ids, sec_counter)
            display_title, _ = split_heading_id(raw_title)
            clean_txt = re.sub(r"`|\*\*|\*", "", display_title).strip()
            if collect_toc and lvl in (2, 3):
                toc.append((lvl, hid, clean_txt))
            title_html = render_inline_html(display_title, None, seen_weapons, allow_links=False)
            out.append(
                f'<h{lvl} id="{hid}">{title_html}'
                f'<a class="mech-anchor" href="#{hid}" aria-label="Link to section">#</a></h{lvl}>'
            )
            if widget_html and not widget_inserted and not has_explicit_widget and lvl == 2 and (
                (widget_anchor and hid == widget_anchor)
                or (not widget_anchor and ("Magnetic" in clean_txt or "磁力" in clean_txt) and sec_counter >= 4)
            ):
                out.append(widget_html)
                widget_inserted = True
            i += 1
            continue
        bm = re.match(r"^(\s*)([*\-])\s+(.*)$", line)
        if bm:
            items_html: list[str] = []
            while i < n:
                m_item = re.match(r"^(\s*)([*\-])\s+(.*)$", lines[i])
                if not m_item:
                    break
                indent = len(m_item.group(1))
                text_parts = [m_item.group(3).strip()]
                i += 1
                while (
                    i < n
                    and lines[i].startswith("  ")
                    and not re.match(r"^\s*([*\-]|\d+\.)\s+", lines[i])
                    and not lines[i].strip().startswith("```")
                    and lines[i].strip()
                ):
                    text_parts.append(lines[i].strip())
                    i += 1
                cls = ' class="sub"' if indent >= 2 else ""
                body = "<br>".join(render_inline_html(tp, linker, seen_weapons) for tp in text_parts)
                items_html.append(f"<li{cls}>{body}</li>")
            out.append('<ul class="mech-list">' + "".join(items_html) + "</ul>")
            continue
        om = re.match(r"^(\s*)(\d+)\.\s+(.*)$", line)
        if om:
            items_html = []
            while i < n:
                m_item = re.match(r"^(\s*)(\d+)\.\s+(.*)$", lines[i])
                if not m_item:
                    break
                text_parts = [m_item.group(3).strip()]
                i += 1
                while (
                    i < n
                    and lines[i].startswith("  ")
                    and not re.match(r"^\s*([*\-]|\d+\.)\s+", lines[i])
                    and not lines[i].strip().startswith("```")
                    and lines[i].strip()
                ):
                    text_parts.append(lines[i].strip())
                    i += 1
                body = "<br>".join(render_inline_html(tp, linker, seen_weapons) for tp in text_parts)
                items_html.append(f"<li>{body}</li>")
            out.append('<ol class="mech-list">' + "".join(items_html) + "</ol>")
            continue
        # Footer italics line already covered by site footer.
        if (s.startswith("*本文由") or s.startswith("*Published by")) and s.endswith("*"):
            i += 1
            continue
        out.append(f"<p>{render_inline_html(s, linker, seen_weapons)}</p>")
        i += 1

    return "\n".join(out), toc, seen_weapons


def beam_widget_html(lang: str) -> str:
    zh = lang == "zh"
    lbl_title = "射线预热曲线与 M² 异常实时试算" if zh else "Interactive Beam Ramp & M² Simulator"
    lbl_sim = "在 WFSim 模拟 →" if zh else "Simulate in WFSim →"
    lbl_weapon = "预设武器（自动载入曲线参数）" if zh else "Weapon Preset (Engine Data)"
    lbl_fr = "射速（跳/秒）" if zh else "Fire Rate (ticks/s)"
    lbl_ms = "多重加成（+%）" if zh else "Multishot (+%)"
    lbl_gap = "停火间隔（秒）" if zh else "Pause Gap (s)"
    lbl_o1 = "首跳伤害占比" if zh else "Tick 1 Damage"
    lbl_o2 = "停火后重启首跳" if zh else "Post-Pause Restart"
    lbl_o3 = "有效射线 → DoT 缩放" if zh else "Merged Beams → DoT Scale"
    lbl_bars = "冷态起手前 8 跳预热曲线" if zh else "Cold-Start Ramp Curve (Ticks 1–8)"
    # value: floor,rise,delay,decay,baseFR,baseBeams,centerFixed(1/0),href
    opts = (
        '<option value="0.20,0.6,0.8,1.2,8,1,0,/weapons/Torid" selected>托里德（灵化）· 20% 下限 · 8 射速</option>'
        '<option value="0.02,0.6,0.8,1.2,12,6,1,/weapons/Phantasma_Prime">幻离子 Prime · 2% 下限 · 中心射线 · 0.5s 换弹</option>'
        '<option value="0.20,0.6,0.8,1.2,12,1,0,/weapons/Tenet_Glaxion">信条·冷冻光束步枪 · 20% 下限 · 2.0s 换弹</option>'
        '<option value="0.20,0.6,0.8,1.2,10,1,0,/weapons/Kuva_Nukor">赤毒·努寇微波枪 · 20% 下限 · 10 射速</option>'
        '<option value="0.20,0.6,0.8,1.2,12,1,0,/weapons/Amprex">安培克斯 · 20% 下限 · 12 射速</option>'
        '<option value="0.70,0.6,0.8,1.2,12,7,1,/weapons/Phage">噬菌者 · 70% 下限 · 中心射线</option>'
        '<option value="0.50,1.0,2.0,2.0,10,2,0,/weapons/Tenet_Quanta">信条·量子切割器 · 50% 下限 · 2.0s 保持</option>'
        '<option value="1.00,0.6,0.8,1.2,12,1,0,/weapons/Furis">盗贼（灵化）· 100% 无预热</option>'
        if zh
        else '<option value="0.20,0.6,0.8,1.2,8,1,0,/weapons/Torid" selected>Torid (Incarnon) · 20% floor · 8 FR</option>'
        '<option value="0.02,0.6,0.8,1.2,12,6,1,/weapons/Phantasma_Prime">Phantasma Prime · 2% floor · center beam · 0.5s reload</option>'
        '<option value="0.20,0.6,0.8,1.2,12,1,0,/weapons/Tenet_Glaxion">Tenet Glaxion · 20% floor · 2.0s reload</option>'
        '<option value="0.20,0.6,0.8,1.2,10,1,0,/weapons/Kuva_Nukor">Kuva Nukor · 20% floor · 10 FR</option>'
        '<option value="0.20,0.6,0.8,1.2,12,1,0,/weapons/Amprex">Amprex · 20% floor · 12 FR</option>'
        '<option value="0.70,0.6,0.8,1.2,12,7,1,/weapons/Phage">Phage · 70% floor · center beam</option>'
        '<option value="0.50,1.0,2.0,2.0,10,2,0,/weapons/Tenet_Quanta">Tenet Quanta · 50% floor · 2.0s grace</option>'
        '<option value="1.00,0.6,0.8,1.2,12,1,0,/weapons/Furis">Furis (Incarnon) · 100% (no ramp)</option>'
    )
    bars_init = "".join(
        f'<div class="mb-col"><div class="mb-val" id="bm-v{k}"></div>'
        f'<div class="mb-track"><div class="mb-fill" id="bm-b{k}"></div></div>'
        f'<div class="mb-lbl">T{k}</div></div>'
        for k in range(1, 9)
    )
    return f"""<div class="mech-calc" id="beam-calculator">
<div class="mc-head"><h3>◈ {lbl_title}</h3><a class="mc-sim-link" id="bm-link" href="/weapons/Torid">{lbl_sim}</a></div>
<div class="mc-grid mc-grid-4">
  <label class="mc-span2">{lbl_weapon}<select id="bm-w">{opts}</select></label>
  <label>{lbl_fr}<input id="bm-fr" type="number" value="8" min="1" max="60" step="0.5"></label>
  <label>{lbl_ms}<input id="bm-ms" type="number" value="200" min="0" max="600" step="10"></label>
  <label>{lbl_gap}<input id="bm-gap" type="number" value="0.5" min="0" max="5" step="0.1"></label>
</div>
<div class="mc-out">
  <div><span>{lbl_o1}</span><strong id="bm-o1">36.7%</strong><small id="bm-s1"></small></div>
  <div><span>{lbl_o2}</span><strong id="bm-o2">100.0%</strong><small id="bm-s2"></small></div>
  <div><span>{lbl_o3}</span><strong id="bm-o3">9.00×</strong><small id="bm-s3"></small></div>
</div>
<div class="mb-wrap">
  <div class="mb-cap">{lbl_bars}</div>
  <div class="mb-bars">{bars_init}</div>
</div>
</div>
<script>(function(){{
  function g(id){{return document.getElementById(id);}}
  var isZh={"true" if zh else "false"};
  function parsePreset(){{
    var p=g("bm-w").value.split(",");
    return {{fl:Number(p[0]),rise:Number(p[1]),del:Number(p[2]),dec:Number(p[3]),fr:Number(p[4]),beams:Number(p[5]),ctr:p[6]==="1",href:p[7]}};
  }}
  function run(resetFr){{
    var pr=parsePreset();
    if(resetFr)g("bm-fr").value=pr.fr;
    var fr=Math.max(0.5,Number(g("bm-fr").value)||pr.fr);
    var ms=Math.max(0,Number(g("bm-ms").value)||0)/100;
    var gap=Math.max(0,Number(g("bm-gap").value)||0);
    var step=1/(fr*pr.rise);
    var t1=pr.fl>=1?1:pr.fl+(1-pr.fl)*Math.min(1,step);
    var fullTick=pr.fl>=1?1:Math.ceil(fr*pr.rise);
    var fullSec=(fullTick/fr).toFixed(2);
    g("bm-o1").textContent=(t1*100).toFixed(1)+"%";
    g("bm-s1").textContent=pr.fl>=1
      ?(isZh?"无预热 · 第 1 跳即满伤":"No ramp · full on Tick 1")
      :(isZh?"第 "+fullTick+" 跳满伤（"+fullSec+"s）":"Full 100% on Tick "+fullTick+" ("+fullSec+"s)");
    var restart, rNote;
    if(pr.fl>=1){{
      restart=1; rNote=isZh?"无预热衰减":"No ramp decay";
    }}else{{
      var idle=Math.max(0,gap-1/fr);
      var after=idle<=pr.del?1:Math.max(0,1-(idle-pr.del)/pr.dec);
      var nextProg=Math.min(1,after+step);
      restart=pr.fl+(1-pr.fl)*nextProg;
      if(idle<=pr.del)rNote=isZh?"保持期（≤"+pr.del+"s · 零衰减）":"Grace hold (≤"+pr.del+"s · 0 decay)";
      else if(after>0)rNote=isZh?"半热重启（残余 "+(after*100).toFixed(0)+"%）":"Warm restart ("+(after*100).toFixed(0)+"% retained)";
      else rNote=isZh?"完全冷重置":"Cold reset";
    }}
    g("bm-o2").textContent=(restart*100).toFixed(1)+"%";
    g("bm-s2").textContent=rNote;
    var eff=pr.ctr?((pr.beams-1)*(1+ms)+1):(pr.beams*(1+ms));
    var ratio=eff/pr.beams;
    var dotScale=ratio*ratio;
    g("bm-o3").textContent=dotScale.toFixed(2)+"×";
    g("bm-s3").textContent=pr.ctr
      ?(eff.toFixed(1)+(isZh?" 束（外圈×"+(1+ms).toFixed(2)+"+1）":" beams (outer×"+(1+ms).toFixed(2)+"+1)"))
      :(eff.toFixed(2)+(isZh?"× 合并（相对步枪 "+ratio.toFixed(2)+"×）":"× merged ("+ratio.toFixed(2)+"× vs rifle)"));
    var lnk=g("bm-link");
    if(lnk)lnk.setAttribute("href",pr.href);
    for(var k=1;k<=8;k++){{
      var mult=pr.fl>=1?1:pr.fl+(1-pr.fl)*Math.min(1,k*step);
      var pct=Math.round(mult*1000)/10;
      var bv=g("bm-v"+k), bb=g("bm-b"+k);
      if(bv)bv.textContent=pct>=99.95?"100%":pct.toFixed(0)+"%";
      if(bb){{bb.style.height=Math.max(4,Math.round(mult*100))+"%";bb.classList.toggle("full",mult>=0.999);}}
    }}
  }}
  var wEl=g("bm-w");
  if(wEl)wEl.addEventListener("change",function(){{run(true);}});
  ["bm-fr","bm-ms","bm-gap"].forEach(function(id){{
    var el=g(id); if(el){{el.addEventListener("input",function(){{run(false);}});el.addEventListener("change",function(){{run(false);}});}}
  }});
  run(false);
}})();</script>"""


def magnetic_widget_html(lang: str) -> str:
    zh = lang == "zh"
    lbl_title = "磁力破防电实时试算" if zh else "Interactive Magnetic Break & S² Simulator"
    lbl_sim = "在 WFSim 模拟 →" if zh else "Simulate in WFSim →"
    lbl_pool = "最大护盾 / 超宏防护" if zh else "Max Shield / Overguard"
    lbl_w = "击破武器档位（原生 W）" if zh else "Breaking Weapon (Innate W)"
    lbl_n = "磁力层数 (1–10)" if zh else "Magnetic Stacks (1–10)"
    lbl_elec = "+电击元素%" if zh else "+Electricity Mod %"
    lbl_sd = "+异常伤害% (S²)" if zh else "+Status Damage % (S²)"
    lbl_proxy = "目标弱点系数 (V, A)" if zh else "Target Weakpoint (V, A)"
    lbl_norm = "基础源值 → 归一化" if zh else "Source → Normalized"
    lbl_s1 = "第一段破防直伤包" if zh else "Stage 1 Break Packet"
    lbl_s2 = "第二段电击每跳" if zh else "Stage 2 Electric Tick"
    lbl_bars = "全 5 档原生 W 破防电单跳对比" if zh else "Stage 2 Electric Tick Across All 5 Weapon W Tiers"
    opts_w = (
        '<option value="0.0,/weapons/Kuva_Nukor">W = 0.0 · 赤毒·努寇 / 全部近战</option>'
        '<option value="0.2,/weapons/Torid">W = 0.2 · 托里德 / 信条·循环</option>'
        '<option value="0.4,/weapons/Vectis_Prime">W = 0.4 · 守望者 Prime</option>'
        '<option value="0.5,/weapons/Laetum" selected>W = 0.5 · 奏凯 / 伯斯顿 Prime</option>'
        '<option value="1.0,/weapons/Lanka">W = 1.0 · 兰卡 / 绝路 Prime</option>'
        if zh
        else '<option value="0.0,/weapons/Kuva_Nukor">W = 0.0 · Kuva Nukor / All Melee</option>'
        '<option value="0.2,/weapons/Torid">W = 0.2 · Torid / Tenet Cycron</option>'
        '<option value="0.4,/weapons/Vectis_Prime">W = 0.4 · Vectis Prime</option>'
        '<option value="0.5,/weapons/Laetum" selected>W = 0.5 · Laetum / Burston Prime</option>'
        '<option value="1.0,/weapons/Lanka">W = 1.0 · Lanka / Rubico Prime</option>'
    )
    opts_p = (
        '<option value="1,2" selected>常规人形 (V=1.0, A=2.0)</option>'
        '<option value="0.05,2">爆破型吞噬者 (V=0.05, A=2.0)</option>'
        '<option value="0,1">科腐巴鲍 / 追随者 (系数 1.0)</option>'
        if zh
        else '<option value="1,2" selected>Standard Humanoid (V=1.0, A=2.0)</option>'
        '<option value="0.05,2">Demolisher Devourer (V=0.05, A=2.0)</option>'
        '<option value="0,1">Techrot Babau / Acolytes (1.0×)</option>'
    )
    tiers = ["0.0", "0.2", "0.4", "0.5", "1.0"]
    bars_init = "".join(
        f'<div class="mb-col"><div class="mb-val" id="mc-bv{idx}"></div>'
        f'<div class="mb-track"><div class="mb-fill" id="mc-bf{idx}"></div></div>'
        f'<div class="mb-lbl">W={t}</div></div>'
        for idx, t in enumerate(tiers)
    )
    return f"""<div class="mech-calc" id="magnetic-calculator">
<div class="mc-head"><h3>◈ {lbl_title}</h3><a class="mc-sim-link" id="mc-link" href="/weapons/Laetum">{lbl_sim}</a></div>
<div class="mc-grid">
  <label>{lbl_pool}<input id="mc-pool" type="number" value="103623" min="1" step="1000"></label>
  <label>{lbl_w}<select id="mc-w">{opts_w}</select></label>
  <label>{lbl_n}<input id="mc-n" type="number" value="10" min="1" max="10"></label>
  <label>{lbl_elec}<input id="mc-elec" type="number" value="165" min="0" step="15"></label>
  <label>{lbl_sd}<input id="mc-sd" type="number" value="0" min="0" step="10"></label>
  <label>{lbl_proxy}<select id="mc-proxy">{opts_p}</select></label>
</div>
<div class="mc-out">
  <div><span>{lbl_norm}</span><strong id="mc-norm">3,454</strong><small id="mc-q">Q = 5,181</small></div>
  <div><span>{lbl_s1}</span><strong id="mc-s1">6,908</strong><small>{"身体 · 剥甲" if zh else "Body · unarmored"}</small></div>
  <div><span>{lbl_s2}</span><strong id="mc-s2">9,153</strong><small id="mc-tot">6 ticks: 54,918</small></div>
</div>
<div class="mb-wrap">
  <div class="mb-cap">{lbl_bars}</div>
  <div class="mb-bars mb-bars-5">{bars_init}</div>
</div>
</div>
<script>(function(){{
  function g(id){{return document.getElementById(id);}}
  var tiers=[0.0,0.2,0.4,0.5,1.0];
  function calcFor(W,Q,V,A,S,elec){{
    var norm=V===0&&A===1?Q:Q/(1+Math.max(W,0)*V);
    var pb=norm*S*A;
    var tick=Math.max(1,0.5*pb*S)*(1+elec);
    return {{norm:norm,pb:pb,tick:tick}};
  }}
  function run(){{
    var pool=Math.max(0,Number(g("mc-pool").value)||0);
    var wp=g("mc-w").value.split(",");
    var W=Number(wp[0])||0, href=wp[1]||"/weapons/Laetum";
    var N=Math.min(10,Math.max(1,Number(g("mc-n").value)||1));
    var elec=(Number(g("mc-elec").value)||0)/100;
    var S=1+(Number(g("mc-sd").value)||0)/100;
    var p=g("mc-proxy").value.split(",").map(Number), V=p[0], A=p[1];
    var Q=pool*0.005*N;
    var cur=calcFor(W,Q,V,A,S,elec);
    var s1=Math.round(cur.pb), s2=Math.round(cur.tick);
    g("mc-norm").textContent=Math.round(cur.norm).toLocaleString();
    g("mc-q").textContent="Q = "+Math.round(Q).toLocaleString();
    g("mc-s1").textContent=s1.toLocaleString();
    g("mc-s2").textContent=s2.toLocaleString();
    g("mc-tot").textContent="6 ticks: "+(s2*6).toLocaleString();
    var lnk=g("mc-link"); if(lnk)lnk.setAttribute("href",href);
    var vals=tiers.map(function(t){{return Math.round(calcFor(t,Q,V,A,S,elec).tick);}});
    var mx=Math.max.apply(null,vals)||1;
    vals.forEach(function(v,idx){{
      var bv=g("mc-bv"+idx), bf=g("mc-bf"+idx);
      if(bv)bv.textContent=v.toLocaleString();
      if(bf){{bf.style.height=Math.max(8,Math.round(v*100/mx))+"%";bf.classList.toggle("full",Math.abs(tiers[idx]-W)<0.001);}}
    }});
  }}
  ["mc-pool","mc-w","mc-n","mc-elec","mc-sd","mc-proxy"].forEach(function(id){{
    var el=g(id); if(el){{el.addEventListener("input",run); el.addEventListener("change",run);}}
  }});
  run();
}})();</script>"""


def extra_hit_widget_html(lang: str) -> str:
    zh = lang == "zh"
    lbl_title = "额外打击段与隐藏物理面板实时试算" if zh else "Interactive Extra Hit & Hidden IPS Simulator"
    lbl_sim = "在 WFSim 模拟 →" if zh else "Simulate in WFSim →"
    lbl_weapon = "预设武器（卡面 → 隐藏 冲/穿/切）" if zh else "Weapon Preset (Card → Hidden I/P/S)"
    lbl_member = "额外打击段成员" if zh else "Extra Hit Source"
    lbl_str = "战甲技能强度 %" if zh else "Ability Strength %"
    lbl_elem = "总元素卡加成 %" if zh else "Total Elemental %"
    lbl_phys = "物理 Mod / 紫卡词条" if zh else "Physical Mod / Riven"
    lbl_fac = "派系歧视 % (F)" if zh else "Faction Bonus % (F)"
    lbl_part = "命中部位倍率" if zh else "Body Part Mult"
    lbl_o1 = "武器直伤（F¹）" if zh else "Weapon Hit (F¹)"
    lbl_o2 = "额外段直伤（F²）" if zh else "Extra Hit (F²)"
    lbl_o3 = "额外段 DoT 单跳（F³）" if zh else "Extra Hit DoT Tick (F³)"
    lbl_bars = "派系歧视三吃阶梯（F¹ → F² → F³）" if zh else "Faction Scaling Ladder (F¹ → F² → F³)"
    # preset value: cardI,cardP,cardS|hidI,hidP,hidS|href
    opts_w = (
        '<option value="1,0,0|0.1,0.8,0.1|/weapons/Akarius_Prime" selected>阿利乌双枪 Prime（100/0/0 → 10/80/10）</option>'
        '<option value="0.1,0.6,0.3|0.1,0.8,0.1|/weapons/Laetum">奏凯 普通（10/60/30 → 10/80/10）</option>'
        '<option value="0.28,0.42,0.3|0,0,0|/weapons/Felarx">逐枭 灵化（28/42/30 → 0/0/0）</option>'
        '<option value="0.25,0.5,0.25|1,0,0|/weapons/Phenmor">凤殁 灵化（25/50/25 → 100/0/0）</option>'
        '<option value="0.1,0.42,0.48|0,0,1|/weapons/Komorex">猛毒（10/42/48 → 0/0/100）</option>'
        '<option value="1,0,0|0.3333,0.3333,0.3333|/weapons/Acceltra_Prime">迅发电浆炮 Prime（100/0/0 → 均分）</option>'
        '<option value="0.3333,0.3333,0.3333|0.3333,0.3333,0.3333|/weapons/Torid">即中 / 射线武器（无错位）</option>'
        if zh
        else '<option value="1,0,0|0.1,0.8,0.1|/weapons/Akarius_Prime" selected>Akarius Prime (100/0/0 → 10/80/10)</option>'
        '<option value="0.1,0.6,0.3|0.1,0.8,0.1|/weapons/Laetum">Laetum Base (10/60/30 → 10/80/10)</option>'
        '<option value="0.28,0.42,0.3|0,0,0|/weapons/Felarx">Felarx Incarnon (28/42/30 → 0/0/0)</option>'
        '<option value="0.25,0.5,0.25|1,0,0|/weapons/Phenmor">Phenmor Incarnon (25/50/25 → 100/0/0)</option>'
        '<option value="0.1,0.42,0.48|0,0,1|/weapons/Komorex">Komorex (10/42/48 → 0/0/100)</option>'
        '<option value="1,0,0|0.3333,0.3333,0.3333|/weapons/Acceltra_Prime">Acceltra Prime (100/0/0 → Equal Thirds)</option>'
        '<option value="0.3333,0.3333,0.3333|0.3333,0.3333,0.3333|/weapons/Torid">Hitscan / Beam (No Mismatch)</option>'
    )
    # member value: baseShare,reweigh(1/0),doublePart(1/0),dotMode(0=none,1=elem,2=gas),scalesStr(1/0)
    opts_m = (
        '<option value="0.30,1,0,1,1" selected>剧毒鞭笞 Saryn 3（30% · 隐藏面板 · 必毒）</option>'
        '<option value="0.60,1,0,1,1">剧毒鞭笞 近战（60% · 隐藏面板 · 必毒）</option>'
        '<option value="0.26,0,1,0,1">真理密语 Xaku 1（26% · 投射物面板 · 双吃弱点）</option>'
        '<option value="0.40,0,0,1,1">蛛丝步法 Oraxia 常态（40% · 直接拷贝 · 最高优先）</option>'
        '<option value="0.80,0,0,1,1">蛛丝步法 Oraxia 壁面攀附（80% · 直接拷贝 · 最高优先）</option>'
        '<option value="0.25,0,0,1,1">补给 Cyte-09 常规（25% · 直接拷贝 · 中优先）</option>'
        '<option value="0.50,0,0,1,1">补给 Cyte-09 狙击（50% · 直接拷贝 · 中优先）</option>'
        '<option value="0.30,0,0,1,1">烙魔符文 Uriel（30% 必火 + 30% 射速 · 中优先）</option>'
        '<option value="0.50,0,0,0,0">霜花 Narin（固定 50% 必冰 · 不吃强度 · 中优先）</option>'
        '<option value="0.75,0,0,2,0">胃无力 Grendel 满腹（固定 75% 必毒气 · 中优先）</option>'
        '<option value="0.25,0,0,1,0">侦察者 完美装填（固定 25% 必火 · 最低优先）</option>'
        if zh
        else '<option value="0.30,1,0,1,1" selected>Toxic Lash — Guns (30% · hidden IPS · Toxin)</option>'
        '<option value="0.60,1,0,1,1">Toxic Lash — Melee (60% · hidden IPS · Toxin)</option>'
        '<option value="0.26,0,1,0,1">Xata&#39;s Whisper (26% · projectile panel · 2× weakpoint)</option>'
        '<option value="0.40,0,0,1,1">Silken Stride — Standing (40% · copies hit · Max prio)</option>'
        '<option value="0.80,0,0,1,1">Silken Stride — Wall-Latch (80% · copies hit · Max prio)</option>'
        '<option value="0.25,0,0,1,1">Resupply — Standard (25% · copies hit · Medium prio)</option>'
        '<option value="0.50,0,0,1,1">Resupply — Sniper (50% · copies hit · Medium prio)</option>'
        '<option value="0.30,0,0,1,1">Demonium Rune — Uriel (30% Heat + 30% FR · Medium prio)</option>'
        '<option value="0.50,0,0,0,0">Sangodae — Narin (50% fixed Cold · Medium prio)</option>'
        '<option value="0.75,0,0,2,0">Gastroparesis — Grendel 5× (75% fixed Gas · Medium prio)</option>'
        '<option value="0.25,0,0,1,0">Reconifex Active Reload (25% fixed Heat · Low prio)</option>'
    )
    opts_p = (
        '<option value="0,0,0">无物理卡（基准）</option>'
        '<option value="1.2,0,0">+120% 冲击</option>'
        '<option value="0,1.2,0" selected>+120% 穿刺</option>'
        '<option value="0,0,1.2">+120% 切割</option>'
        '<option value="-1.0,0,0">-100% 冲击紫卡负词条</option>'
        if zh
        else '<option value="0,0,0">No physical mod (Baseline)</option>'
        '<option value="1.2,0,0">+120% Impact</option>'
        '<option value="0,1.2,0" selected>+120% Puncture</option>'
        '<option value="0,0,1.2">+120% Slash</option>'
        '<option value="-1.0,0,0">-100% Impact Riven Curse</option>'
    )
    opts_pt = (
        '<option value="1" selected>1× 躯干</option>'
        '<option value="3">3× 爆头弱点</option>'
        if zh
        else '<option value="1" selected>1× Body</option>'
        '<option value="3">3× Headshot</option>'
    )
    no_dot_txt = "虚空 / 冰冻（无持续跳伤）" if zh else "Void / Cold (no DoT)"
    return f"""<div class="mech-calc" id="extra-hit-calculator">
<div class="mc-head"><h3>◈ {lbl_title}</h3><a class="mc-sim-link" id="eh-link" href="/weapons/Akarius_Prime">{lbl_sim}</a></div>
<div class="mc-grid">
  <label>{lbl_weapon}<select id="eh-w">{opts_w}</select></label>
  <label>{lbl_member}<select id="eh-m">{opts_m}</select></label>
  <label>{lbl_phys}<select id="eh-phys">{opts_p}</select></label>
</div>
<div class="mc-grid mc-grid-eh4">
  <label>{lbl_str}<input id="eh-str" type="number" value="100" min="10" step="25"></label>
  <label>{lbl_elem}<input id="eh-elem" type="number" value="180" min="0" step="30"></label>
  <label>{lbl_fac}<input id="eh-fac" type="number" value="55" min="0" step="5"></label>
  <label>{lbl_part}<select id="eh-part">{opts_pt}</select></label>
</div>
<div class="mc-out">
  <div><span>{lbl_o1}</span><strong id="eh-o1">434</strong><small id="eh-s1"></small></div>
  <div><span>{lbl_o2}</span><strong id="eh-o2">271</strong><small id="eh-s2"></small></div>
  <div><span>{lbl_o3}</span><strong id="eh-o3">399</strong><small id="eh-s3"></small></div>
</div>
<div class="mb-wrap">
  <div class="mb-cap">{lbl_bars}</div>
  <div class="mb-bars mb-bars-3">
    <div class="mb-col"><div class="mb-val" id="eh-fv1">1.55×</div><div class="mb-track"><div class="mb-fill" id="eh-fb1"></div></div><div class="mb-lbl">F¹ Hit</div></div>
    <div class="mb-col"><div class="mb-val" id="eh-fv2">2.40×</div><div class="mb-track"><div class="mb-fill" id="eh-fb2"></div></div><div class="mb-lbl">F² Extra Hit</div></div>
    <div class="mb-col"><div class="mb-val" id="eh-fv3">3.72×</div><div class="mb-track"><div class="mb-fill full" id="eh-fb3"></div></div><div class="mb-lbl">F³ DoT</div></div>
  </div>
</div>
</div>
<script>(function(){{
  function g(id){{return document.getElementById(id);}}
  var noDot={json.dumps(no_dot_txt, ensure_ascii=False)};
  var isZh={"true" if zh else "false"};
  function run(){{
    var wp=g("eh-w").value.split("|");
    var card=wp[0].split(",").map(Number), hid=wp[1].split(",").map(Number), href=wp[2]||"/weapons/Akarius_Prime";
    var mp=g("eh-m").value.split(",").map(Number);
    var scalesStr=mp.length<5||mp[4]===1;
    var strMult=scalesStr?(Math.max(10,Number(g("eh-str").value)||100)/100):1;
    var share=mp[0]*strMult;
    var reweigh=mp[1]===1, dblPart=mp[2]===1, dotMode=mp[3];
    var elem=Math.max(0,Number(g("eh-elem").value)||0)/100;
    var phys=g("eh-phys").value.split(",").map(Number);
    var F=1+Math.max(0,Number(g("eh-fac").value)||0)/100;
    var part=Number(g("eh-part").value)||1;
    var base=100;
    var cBr=Math.max(0.01,1+elem+card[0]*phys[0]+card[1]*phys[1]+card[2]*phys[2]);
    var hBr=Math.max(0.01,1+elem+hid[0]*phys[0]+hid[1]*phys[1]+hid[2]*phys[2]);
    var bBr=1+elem;
    var hit=base*cBr*part*F;
    var effBr=reweigh?hBr:cBr;
    var xh=base*effBr*part*(dblPart?part:1)*share*F*F;
    var xhBase=base*bBr*part*(dblPart?part:1)*share*F*F;
    var delta=(xh/xhBase-1)*100;
    var matchMod=dotMode===2?0:(elem>=0.9?0.9:elem);
    g("eh-o1").textContent=hit.toFixed(1);
    g("eh-s1").textContent=(isZh?"卡面括号 ":"Card bracket ")+cBr.toFixed(2)+"×";
    g("eh-o2").textContent=xh.toFixed(1);
    g("eh-s2").textContent=(isZh?"实际括号 ":"Eff. bracket ")+effBr.toFixed(2)+"× ("+(delta>=0?"+":"")+delta.toFixed(1)+"%)";
    if(dotMode>0){{
      var tick=0.5*xh*(1+matchMod)*F;
      g("eh-o3").textContent=tick.toFixed(1);
      g("eh-s3").textContent=(isZh?"6 跳累计 ":"6 ticks: ")+(tick*6).toFixed(0);
    }}else{{
      g("eh-o3").textContent="—";
      g("eh-s3").textContent=noDot;
    }}
    var lnk=g("eh-link"); if(lnk)lnk.setAttribute("href",href);
    var f1=F, f2=F*F, f3=F*F*F, mx=Math.max(f3,1);
    g("eh-fv1").textContent=f1.toFixed(2)+"×"; g("eh-fb1").style.height=Math.max(12,Math.round(f1*100/mx))+"%";
    g("eh-fv2").textContent=f2.toFixed(2)+"×"; g("eh-fb2").style.height=Math.max(12,Math.round(f2*100/mx))+"%";
    g("eh-fv3").textContent=f3.toFixed(2)+"×"; g("eh-fb3").style.height="100%";
  }}
  ["eh-w","eh-m","eh-phys","eh-str","eh-elem","eh-fac","eh-part"].forEach(function(id){{
    var el=g(id); if(el){{el.addEventListener("input",run); el.addEventListener("change",run);}}
  }});
  run();
}})();</script>"""


def multishot_widget_html(lang: str) -> str:
    zh = lang == "zh"
    lbl_title = "特殊多重射击与异构弹头实时试算" if zh else "Interactive Special Multishot Simulator"
    lbl_sim = "在 WFSim 模拟 →" if zh else "Simulate in WFSim →"
    lbl_preset = "选择特殊多重武器 / 形态" if zh else "Special Multishot Weapon / Mode"
    lbl_ms = "多重射击加成 % (MS)" if zh else "Multishot Bonus % (MS)"
    lbl_cc = "暴击几率加成 %" if zh else "Crit Chance Bonus %"
    lbl_cd = "暴击伤害加成 %" if zh else "Crit Damage Bonus %"
    lbl_o1 = "主弹头 / 基准单发" if zh else "Primary / Base Unit"
    lbl_o2 = "多重额外弹头 / 增量" if zh else "Extra MS Unit / Gain"
    lbl_o3 = "单发真实倍率 vs 名义" if zh else "True Scaling vs. Nominal"
    lbl_bars = "单发伤害倍率对比（基准 vs 真实输出 vs 名义线性）" if zh else "Per-Shot Output Comparison (Base vs. True vs. Nominal Linear)"
    # value format: kind|baseN|d1|r1|cc1|cd1|d2|r2|cc2|cd2|href|noteEn|noteZh
    # kind: asym (B own + (M-B) ms), hitscan_aoe (M*d1 + 1*r1), center_beam (1+(B-1)*(1+ms)), dmg_conv (linear dmg, 1x sc), orb (1 orb, floor(3*M) bodies)
    presets = [
        ("asym|1|50|140|0.44|3.4|50|80|0.32|3.0|/weapons/Latron_Prime|MS pellets drop to base Latron (80 rad, 32%/3.0×)|多重弹片退化为普通拉特昂（80 爆、32%/3.0×）",
         "拉特昂 Prime（灵化）— 异构降档" if zh else "Latron Prime (Incarnon) — Downgraded MS", True),
        ("asym|1|50|100|0.48|3.4|50|100|0.48|3.4|/weapons/Latron_Wraith|Zero downgrade — beats Prime above M = 1.37|零降档 — 多重超 1.37 即反超 Prime",
         "拉特昂·亡魂（灵化）— 对照组无降档" if zh else "Latron Wraith (Incarnon) — Control (No Downgrade)", False),
        ("asym|10|26|0|0.18|2.0|40|0|0.04|1.5|/weapons/Tenet_Detron|Pellets #11+ swap to 40 Rad, 4%/1.5×, 13–26 m falloff|第 11 颗起切 40 辐射、4%/1.5×、13–26 m 衰减",
         "信条·德特昂（主射）— 裸暴赚 / 双暴亏" if zh else "Tenet Detron (Primary) — Raw Gain / Crit Loss", False),
        ("asym|1|50|155|0.27|2.1|100|205|0.25|2.0|/weapons/Kuva_Grattler|Archwing MS shells jump +48.8% base (super-linear!)|空战多重弹头基伤反涨 +48.8%（超线性！）",
         "赤毒·葛拉特勒（空战）— 超线性多重" if zh else "Kuva Grattler (Archwing) — Super-Linear MS", False),
        ("asym|1|140|235|0.27|2.0|140|235|0.25|2.0|/weapons/Kuva_Grattler|Atmosphere MS shells dip 27% → 25% CC/SC|大气层多重暴/触从 27% 微降至 25%",
         "赤毒·葛拉特勒（大气层）— 暴/触微降" if zh else "Kuva Grattler (Atmosphere) — Mild CC/SC Dip", False),
        ("asym|1|225|310|0.25|2.0|100|205|0.25|2.0|/weapons/Grattler|Archwing MS shells drop 535 → 305 (-43.0%)|空战多重弹头从 535 缩水至 305（-43.0%）",
         "葛拉特勒（空战）— 异构缩水" if zh else "Grattler (Archwing) — Downgraded MS", False),
        ("hitscan_aoe|1|500|700|0.34|2.6|0|0|0|0|/weapons/Zylok_Prime|700 Heat blast fires 1× per pull regardless of MS|700 火焰爆炸固定每枪 1 次，不吃多重",
         "席尔火枪 Prime（灵化）— 爆炸固定 1×" if zh else "Zylok Prime (Incarnon) — 1× Fixed Blast", False),
        ("hitscan_aoe|1|70|70|0.30|3.0|0|0|0|0|/weapons/Braton_Prime|70 Heat blast fires 1× per pull (M41 calibrated)|70 火焰爆炸固定每枪 1 次（实测校准）",
         "布莱顿 Prime（灵化）— 爆炸固定 1×" if zh else "Braton Prime (Incarnon) — 1× Fixed Blast", False),
        ("hitscan_aoe|1|13|13|0.36|3.0|0|0|0|0|/weapons/Burston_Prime|13 Heat blast fires 1× per pull (takes_multishot: false)|13 火焰爆炸固定每枪 1 次（不吃多重）",
         "伯斯顿 Prime（灵化）— 爆炸固定 1×" if zh else "Burston Prime (Incarnon) — 1× Fixed Blast", False),
        ("hitscan_aoe|1|85|50|0.24|2.2|0|0|0|0|/weapons/Trumna_Prime|50 Heat blast fires 1× per pull; direct scales M×|50 火焰爆炸固定 1 次，仅直击吃多重",
         "灭杀者 Prime（主射）— 爆炸固定 1×" if zh else "Trumna Prime (Primary) — 1× Fixed Blast", False),
        ("center_beam|6|15|0|0.11|2.0|0|0|0|0|/weapons/Phantasma_Prime|1 center beam fixed; 5 outer beams scale (M² DoT)|中心 1 束锁死，5 外圈吃多重（合并 M² DoT）",
         "幻离子 Prime — 中心射线锁死" if zh else "Phantasma Prime — Unscaled Center Beam", False),
        ("dmg_conv|6|32|228|0.10|2.9|0|0|0|0|/weapons/Arbucep|Fixed 6 missiles × exact (1+MS) dmg & DoT · 1× SC|固定 6 枚导弹精确乘 (1+MS) 与 DoT · 触发 1×",
         "蕈菇 — 多重转连续直伤" if zh else "Arbucep — Multishot to Continuous Damage", False),
        ("orb|1|280|200|0.20|2.0|0|0|0|0|/weapons/Grimoire|Always 1 orb; crowd pulse strikes floor(3 × M) bodies|永远 1 颗电球，单跳群体命中 floor(3 × M) 人",
         "魔典（次要电球）— 单球转连锁" if zh else "Grimoire (Alt Orb) — Multishot to Chain Targets", False),
    ]
    opts_html = "".join(
        f'<option value="{html_mod.escape(val, quote=True)}"{" selected" if sel else ""}>{html_mod.escape(label)}</option>'
        for val, label, sel in presets
    )
    b1_lbl = "基准 (0% MS)" if zh else "Base (0% MS)"
    b2_lbl = "真实单发" if zh else "True Shot"
    b3_lbl = "名义线性" if zh else "Nominal Linear"
    return f"""<div class="mech-calc" id="multishot-calculator">
<div class="mc-head"><h3>◈ {lbl_title}</h3><a class="mc-sim-link" id="ms-link" href="/weapons/Latron_Prime">{lbl_sim}</a></div>
<div class="mc-grid">
  <label style="grid-column:span 2">{lbl_preset}<select id="ms-p">{opts_html}</select></label>
  <label>{lbl_ms}<input id="ms-ms" type="number" value="230" min="0" step="10"></label>
</div>
<div class="mc-grid">
  <label>{lbl_cc}<input id="ms-cc" type="number" value="200" min="0" step="20"></label>
  <label>{lbl_cd}<input id="ms-cd" type="number" value="120" min="0" step="15"></label>
  <div style="display:flex;align-items:flex-end;font-size:12px;color:var(--text-2);padding-bottom:6px" id="ms-note"></div>
</div>
<div class="mc-out">
  <div><span>{lbl_o1}</span><strong id="ms-o1">1,815</strong><small id="ms-s1"></small></div>
  <div><span>{lbl_o2}</span><strong id="ms-o2">829</strong><small id="ms-s2"></small></div>
  <div><span>{lbl_o3}</span><strong id="ms-o3">2.05×</strong><small id="ms-s3"></small></div>
</div>
<div class="mb-wrap">
  <div class="mb-cap">{lbl_bars}</div>
  <div class="mb-bars mb-bars-3">
    <div class="mb-col"><div class="mb-val" id="ms-v1">1.00×</div><div class="mb-track"><div class="mb-fill" id="ms-b1"></div></div><div class="mb-lbl">{b1_lbl}</div></div>
    <div class="mb-col"><div class="mb-val" id="ms-v2">2.05×</div><div class="mb-track"><div class="mb-fill full" id="ms-b2"></div></div><div class="mb-lbl">{b2_lbl}</div></div>
    <div class="mb-col"><div class="mb-val" id="ms-v3">3.30×</div><div class="mb-track"><div class="mb-fill" id="ms-b3"></div></div><div class="mb-lbl">{b3_lbl}</div></div>
  </div>
</div>
</div>
<script>(function(){{
  function g(id){{return document.getElementById(id);}}
  var isZh={"true" if zh else "false"};
  function avgCrit(cc,cd,ccm,cdm){{
    var c=Math.max(0,cc*(1+ccm));
    var d=Math.max(1,cd*(1+cdm));
    return 1+c*(d-1);
  }}
  function run(){{
    var p=g("ms-p").value.split("|");
    var kind=p[0], B=Number(p[1]), d1=Number(p[2]), r1=Number(p[3]), cc1=Number(p[4]), cd1=Number(p[5]);
    var d2=Number(p[6]), r2=Number(p[7]), cc2=Number(p[8]), cd2=Number(p[9]);
    var href=p[10], note=isZh?p[12]:p[11];
    var ms=Math.max(0,Number(g("ms-ms").value)||0)/100;
    var ccm=Math.max(0,Number(g("ms-cc").value)||0)/100;
    var cdm=Math.max(0,Number(g("ms-cd").value)||0)/100;
    var nom=1+ms, M=B*nom;
    var ownU=0, extraU=0, baseShot=0, trueShot=0, s1="", s2="", s3="";
    if(kind==="asym"){{
      var c1=avgCrit(cc1,cd1,ccm,cdm), c2=avgCrit(cc2,cd2,ccm,cdm);
      ownU=(d1+r1)*c1;
      extraU=(d2+r2)*c2;
      baseShot=B*ownU;
      trueShot=B*ownU+(M-B)*extraU;
      var ratio=extraU/ownU;
      s1=(isZh?"原弹 ":"Own ")+(r1>0?(isZh?"直+爆 ":"D+R "):"")+"× "+B;
      s2=(isZh?"占原弹 ":"vs own ")+(ratio*100).toFixed(1)+"%"+" ("+(ratio>=1?"+":"")+((ratio-1)*100).toFixed(1)+"%)";
    }}else if(kind==="hitscan_aoe"){{
      var c=avgCrit(cc1,cd1,ccm,cdm);
      var dir=d1*c, rad=r1*c;
      ownU=dir+rad;
      extraU=dir;
      baseShot=ownU;
      trueShot=M*dir+rad;
      s1=(isZh?"直击 ":"Direct ")+dir.toFixed(0)+(isZh?" + 爆炸 ":" + AoE ")+rad.toFixed(0);
      s2=(isZh?"每+1多重仅加直击 ":"Each +1 MS adds direct only ")+dir.toFixed(0);
    }}else if(kind==="center_beam"){{
      var c=avgCrit(cc1,cd1,ccm,cdm);
      var effBeams=1+(B-1)*nom;
      ownU=B*d1*c;
      extraU=(effBeams-B)*d1*c;
      baseShot=ownU;
      trueShot=effBeams*d1*c;
      s1=(isZh?"基础 ":"Base ")+B+(isZh?" 束 (5外+1中)":" beams (5+1)");
      s2=(isZh?"实际 ":"Actual ")+effBeams.toFixed(1)+(isZh?" 束 (线性 ":" beams (linear ")+M.toFixed(1)+")";
    }}else if(kind==="dmg_conv"){{
      var c=avgCrit(cc1,cd1,ccm,cdm);
      ownU=B*(d1+r1)*c;
      extraU=ownU*ms;
      baseShot=ownU;
      trueShot=ownU*nom;
      s1=(isZh?"固定 6 枚导弹基准":"Fixed 6 missiles base");
      s2=(isZh?"精确连续倍率 ":"Exact continuous ")+nom.toFixed(2)+"× · "+(isZh?"触发频率 1×":"SC freq 1×");
    }}else{{
      var c=avgCrit(cc1,cd1,ccm,cdm);
      var baseBodies=3, curBodies=Math.floor(3*nom);
      ownU=baseBodies*d1*c;
      extraU=(curBodies-baseBodies)*d1*c;
      baseShot=ownU;
      trueShot=curBodies*d1*c;
      s1=(isZh?"1.0 多重单跳 ":"At 1.0 MS: ")+baseBodies+(isZh?" 目标":" bodies/pulse");
      s2=(isZh?"当前单跳 ":"Now: ")+curBodies+(isZh?" 目标 (永远 1 球)":" bodies/pulse (always 1 orb)");
    }}
    var eff=trueShot/Math.max(baseShot,1e-9);
    var loss=(eff/nom-1)*100;
    g("ms-o1").textContent=ownU.toFixed(0);
    g("ms-s1").textContent=s1;
    g("ms-o2").textContent=extraU.toFixed(0);
    g("ms-s2").textContent=s2;
    g("ms-o3").textContent=eff.toFixed(2)+"×";
    g("ms-s3").textContent=(isZh?"名义 ":"Nom. ")+nom.toFixed(2)+"× ("+(loss>=0?"+":"")+loss.toFixed(1)+"%)";
    var nt=g("ms-note"); if(nt)nt.textContent=note;
    var lnk=g("ms-link"); if(lnk)lnk.setAttribute("href",href);
    var mx=Math.max(1,eff,nom);
    g("ms-v1").textContent="1.00×"; g("ms-b1").style.height=Math.max(10,Math.round(100/mx))+"%";
    g("ms-v2").textContent=eff.toFixed(2)+"×"; g("ms-b2").style.height=Math.max(10,Math.round(eff*100/mx))+"%";
    g("ms-v3").textContent=nom.toFixed(2)+"×"; g("ms-b3").style.height=Math.max(10,Math.round(nom*100/mx))+"%";
  }}
  ["ms-p","ms-ms","ms-cc","ms-cd"].forEach(function(id){{
    var el=g(id); if(el){{el.addEventListener("input",run); el.addEventListener("change",run);}}
  }});
  run();
}})();</script>"""


MECH_CSS = """
.mech-wrap{max-width:1060px;margin:0 auto;padding:20px 18px 64px}
.mech-head{margin:0 0 22px;padding-bottom:16px;border-bottom:1px solid var(--line)}
.mech-eyebrow,.mech-head .mech-eyebrow{font-size:11px;font-weight:700;letter-spacing:.17em;text-transform:uppercase;color:var(--gold);margin:0 0 8px}
.mech-head h1{margin:0 0 8px;font-size:28px;line-height:1.22;letter-spacing:-.015em}
.mech-head p{margin:0;color:var(--text-2);max-width:740px;font-size:14.5px;line-height:1.62}
.mech-cards{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}
@media(max-width:760px){.mech-cards{grid-template-columns:1fr}}
.mech-card{display:flex;flex-direction:column;gap:8px;padding:18px 20px;background:var(--surface);border:1px solid var(--line);border-radius:12px;text-decoration:none;color:var(--text);transition:border-color .14s,transform .14s}
.mech-card:hover{border-color:var(--gold);transform:translateY(-1px)}
.mech-card-cat{font-size:10.5px;font-weight:700;letter-spacing:.14em;text-transform:uppercase;color:var(--gold)}
.mech-card h2{margin:0;font-size:18px;line-height:1.3;color:var(--text)}
.mech-card p{margin:0;font-size:13.5px;color:var(--text-2);line-height:1.58}
.mech-card-meta{margin-top:auto;padding-top:10px;border-top:1px solid var(--line);display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;font-size:11.5px;color:var(--muted)}
.mech-card-tag{display:inline-flex;align-items:center;height:20px;padding:0 7px;border-radius:4px;font-size:11px;font-weight:600;background:var(--panel2);color:var(--text-2);border:1px solid var(--line)}
.mech-layout{display:grid;grid-template-columns:minmax(0,1fr) 248px;gap:22px;align-items:start}
.mech-article{background:var(--surface);border:1px solid var(--line);border-radius:12px;padding:26px 30px;min-width:0}
@media(max-width:600px){.mech-article{padding:16px}}
.mech-crumb{font-size:12.5px;color:var(--muted);margin-bottom:8px;display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.mech-crumb a{color:var(--text-2);text-decoration:none}
.mech-crumb a:hover{color:var(--accent)}
.mech-article h1{margin:0 0 8px;font-size:28px;line-height:1.22;letter-spacing:-.015em}
.mech-subtitle{margin:0 0 14px;font-size:15px;line-height:1.58;color:var(--text-2);max-width:680px}
.mech-meta{display:flex;gap:10px;flex-wrap:wrap;align-items:center;font-size:12px;color:var(--muted);padding-bottom:14px;margin-bottom:18px;border-bottom:1px solid var(--line)}
.mech-badge{display:inline-flex;align-items:center;gap:4px;height:22px;padding:0 8px;border-radius:999px;font-size:11.5px;font-weight:600;line-height:1;background:color-mix(in srgb,var(--gold) 14%,transparent);color:var(--gold);border:1px solid color-mix(in srgb,var(--gold) 32%,transparent)}
.mech-meta a{color:var(--accent);text-decoration:none}
.mech-article h2{margin:30px 0 12px;padding-bottom:7px;border-bottom:1px solid var(--line);font-size:19px;line-height:1.35;scroll-margin-top:76px}
.mech-article h3{margin:20px 0 8px;font-size:15.5px;color:var(--text);scroll-margin-top:76px}
.mech-article h4{margin:14px 0 6px;font-size:14px;color:var(--text-2)}
.mech-anchor{margin-left:6px;font-size:12px;color:var(--muted);text-decoration:none;opacity:.45}
.mech-anchor:hover{opacity:1;color:var(--accent)}
.mech-article p{margin:0 0 12px;font-size:14.5px;line-height:1.74}
.mech-article hr{border:0;border-top:1px solid var(--line);margin:22px 0}
.mech-article code{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.88em;background:var(--panel2);padding:1px 5px;border-radius:4px}
.mech-formula{margin:12px 0;padding:12px 15px;background:var(--panel3);border:1px solid var(--line);border-left:3px solid var(--accent);border-radius:6px;overflow-x:auto;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:12.5px;line-height:1.65}
.mech-formula code{background:none;padding:0}
.mech-note{margin:12px 0;padding:11px 14px;background:var(--panel3);border:1px solid var(--line);border-left:3px solid var(--gold);border-radius:6px;color:var(--text-2);font-size:13.5px;line-height:1.65}
.mech-infobox{margin:0 0 18px;border:1px solid var(--line);border-radius:10px;background:var(--panel3);overflow:hidden}
.mi-head{padding:8px 14px;background:var(--panel2);border-bottom:1px solid var(--line);font-size:11px;font-weight:700;text-transform:uppercase;letter-spacing:.07em;color:var(--gold);display:flex;align-items:center;justify-content:space-between}
.mi-grid{margin:0;padding:12px 14px;display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px 18px}
@media(max-width:640px){.mi-grid{grid-template-columns:1fr}}
.mi-item dt{font-size:11px;font-weight:700;text-transform:uppercase;letter-spacing:.04em;color:var(--muted);margin:0 0 2px}
.mi-item dd{margin:0;font-size:13.5px;line-height:1.48;color:var(--text)}
.mech-callout{margin:16px 0;border-radius:8px;border:1px solid var(--line);background:var(--panel3);overflow:hidden}
.mech-callout .mc-title{padding:8px 14px;font-size:12px;font-weight:700;text-transform:uppercase;letter-spacing:.05em;border-bottom:1px solid var(--line)}
.mech-callout .mc-body{padding:11px 14px;font-size:14px;line-height:1.68}
.mech-callout .mc-body>:last-child{margin-bottom:0}
.mech-tldr{border-left:3px solid var(--gold)}
.mech-tldr .mc-title{color:var(--gold);background:color-mix(in srgb,var(--gold) 8%,transparent)}
.mech-build{border-left:3px solid var(--good)}
.mech-build .mc-title{color:var(--good-text);background:color-mix(in srgb,var(--good) 9%,transparent)}
.mech-myth{margin:10px 0;border:1px solid var(--line);border-radius:8px;overflow:hidden;background:var(--panel3)}
.mm-row{display:grid;grid-template-columns:72px minmax(0,1fr);gap:10px;padding:9px 13px;font-size:13.5px;line-height:1.6;align-items:baseline}
@media(max-width:520px){.mm-row{grid-template-columns:1fr;gap:4px}}
.mm-bad{background:color-mix(in srgb,var(--critical) 6%,transparent);border-bottom:1px solid var(--line);color:var(--text-2)}
.mm-ok{color:var(--text)}
.mm-tag{display:inline-flex;align-items:center;justify-content:center;height:20px;padding:0 6px;border-radius:4px;font-size:10px;font-weight:800;letter-spacing:.06em;line-height:1}
.mm-bad .mm-tag{background:color-mix(in srgb,var(--critical) 16%,transparent);color:var(--critical)}
.mm-ok .mm-tag{background:color-mix(in srgb,var(--good) 16%,transparent);color:var(--good-text)}
.mech-example{margin:12px 0 16px;border:1px solid var(--line);border-radius:8px;background:var(--panel3)}
.mech-example>summary{cursor:pointer;padding:10px 14px;font-size:13.5px;font-weight:600;color:var(--text);list-style:none;display:flex;align-items:center;justify-content:space-between;gap:10px}
.mech-example>summary::-webkit-details-marker{display:none}
.mech-example>summary::after{content:"▸";color:var(--accent);font-size:13px;flex:none;transition:transform .14s}
.mech-example[open]>summary{border-bottom:1px solid var(--line)}
.mech-example[open]>summary::after{transform:rotate(90deg)}
.mech-example-body{padding:12px 14px}
.mech-example-body>:last-child{margin-bottom:0}
.mech-figure{position:relative;margin:16px 0;padding:14px;background:var(--panel3);border:1px solid var(--line);border-radius:10px}
.mf-tools{display:flex;justify-content:flex-end;margin:-4px 0 6px}
.mf-save{display:inline-flex;align-items:center;gap:4px;height:22px;padding:0 8px;border-radius:5px;font:inherit;font-size:11px;font-weight:600;line-height:1;background:var(--surface);border:1px solid var(--line);color:var(--muted);cursor:pointer;transition:color .12s,border-color .12s}
.mf-save:hover{color:var(--accent);border-color:var(--accent)}
.mech-figure svg{display:block;width:100%;height:auto;font-family:inherit}
.mech-figure figcaption{margin-top:8px;font-size:12px;color:var(--muted);line-height:1.5;text-align:center}
.mech-fallback{margin:0 0 16px;padding:10px 14px;border-radius:8px;border:1px solid color-mix(in srgb,var(--accent) 35%,transparent);background:color-mix(in srgb,var(--accent) 8%,transparent);font-size:13px;line-height:1.55;color:var(--text)}
.mech-cite{margin:24px 0 0;padding:14px 16px;border-radius:10px;border:1px solid var(--line);background:var(--panel3)}
.mech-cite h3{margin:0 0 6px;font-size:12px;font-weight:700;text-transform:uppercase;letter-spacing:.06em;color:var(--gold)}
.mech-cite p{margin:0 0 10px;font-size:13px;line-height:1.55;color:var(--text-2)}
.mech-cite-acts{display:flex;flex-wrap:wrap;gap:7px}
.mech-related{margin:22px 0 0}
.mech-related h3{margin:0 0 10px;font-size:12px;font-weight:700;text-transform:uppercase;letter-spacing:.06em;color:var(--muted)}
.mech-rel-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px}
@media(max-width:640px){.mech-rel-grid{grid-template-columns:1fr}}
.mech-rel-card{display:flex;flex-direction:column;gap:4px;padding:12px 14px;border-radius:8px;border:1px solid var(--line);background:var(--panel3);text-decoration:none;color:var(--text);transition:border-color .12s}
.mech-rel-card:hover{border-color:var(--gold)}
.mech-rel-card span{font-size:10.5px;font-weight:700;letter-spacing:.12em;text-transform:uppercase;color:var(--gold)}
.mech-rel-card strong{font-size:14px;color:var(--text)}
.mech-rel-card small{font-size:12px;color:var(--text-2);line-height:1.45}
.mech-list{margin:6px 0 12px;padding-left:20px;font-size:14.5px;line-height:1.7}
.mech-list li{margin-bottom:5px}
.mech-list li.sub{margin-left:18px;list-style-type:circle}
.mech-table-wrap{overflow-x:auto;margin:12px 0}
.mech-table{width:100%;border-collapse:collapse;font-size:13px;line-height:1.52}
.mech-table th{background:var(--panel2);border-bottom:1px solid var(--line);padding:8px 10px;font-size:12px;color:var(--text-2);white-space:nowrap}
.mech-table td{border-bottom:1px solid var(--line);padding:8px 10px;vertical-align:top}
.mech-table tr:hover td{background:var(--panel3)}
.wlink{display:inline-flex;align-items:center;gap:4px;color:var(--accent);text-decoration:none;vertical-align:baseline}
.wlink span{border-bottom:1px dotted color-mix(in srgb,var(--accent) 45%,transparent)}
.wlink:hover span{border-bottom-style:solid}
.wicon{width:22px;height:15px;object-fit:contain;flex:none;vertical-align:-2px;filter:drop-shadow(0 0 1px rgba(0,0,0,.35))}
.mech-wlist a{display:inline-flex;align-items:center;gap:4px;font-size:12px;padding:3px 7px;border-radius:5px;background:var(--panel2);border:1px solid var(--line);color:var(--text);text-decoration:none}
.mech-wlist a:hover{border-color:var(--accent);color:var(--accent)}
.mech-flow{list-style:none;margin:12px 0;padding:12px 14px;background:var(--panel3);border:1px solid var(--line);border-radius:8px;display:grid;gap:8px}
.mf-node{padding:7px 10px;background:var(--surface);border:1px solid var(--line);border-radius:6px}
.mf-label{font-weight:600;font-size:13px;color:var(--text)}
.mf-next{font-size:12px;color:var(--text-2);margin-top:3px}
.mech-aside{position:sticky;top:64px;display:flex;flex-direction:column;gap:12px}
@media(max-width:880px){.mech-layout{grid-template-columns:1fr}.mech-aside{position:static;top:auto;order:0}}
.mech-box{background:var(--surface);border:1px solid var(--line);border-radius:10px;padding:13px 14px}
.mech-box h3{margin:0 0 8px;font-size:11.5px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted)}
.mech-toc{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:3px;font-size:12.5px}
.mech-toc li.l3{padding-left:10px;font-size:12px}
.mech-toc a{display:block;padding:2px 0 2px 8px;border-left:2px solid transparent;color:var(--text-2);text-decoration:none;transition:color .12s,border-color .12s}
.mech-toc a:hover{color:var(--accent)}
.mech-toc a.active{color:var(--accent);border-left-color:var(--accent);font-weight:600}
.mech-wlist{display:flex;flex-wrap:wrap;gap:5px}
.mech-btn{display:inline-flex;align-items:center;gap:4px;padding:3px 8px;border-radius:6px;font:inherit;font-size:12px;background:var(--panel2);border:1px solid var(--line);color:var(--text);cursor:pointer}
.mech-btn:hover{border-color:var(--accent);color:var(--accent)}
.mech-aside-links{display:flex;flex-wrap:wrap;gap:10px;font-size:12px;color:var(--muted);padding:0 4px}
.mech-aside-links a,.mech-aside-links button{background:none;border:0;padding:0;font:inherit;color:var(--muted);text-decoration:none;cursor:pointer}
.mech-aside-links a:hover,.mech-aside-links button:hover{color:var(--accent)}
.mech-calc{margin:16px 0;padding:14px 16px;background:var(--panel3);border:1px solid var(--line);border-radius:10px}
.mc-head{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;margin-bottom:10px}
.mc-head h3,.mech-calc>h3{margin:0 0 10px;font-size:14px}
.mc-head h3{margin:0}
.mc-sim-link{font-size:12px;font-weight:600;color:var(--accent);text-decoration:none;padding:3px 9px;border-radius:6px;background:var(--surface);border:1px solid var(--line)}
.mc-sim-link:hover{border-color:var(--accent)}
.mc-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;margin-bottom:10px}
.mc-grid-4{grid-template-columns:repeat(5,minmax(0,1fr))}
.mc-grid-eh4{grid-template-columns:repeat(4,minmax(0,1fr))}
.mc-span2{grid-column:span 2}
@media(max-width:700px){.mc-grid,.mc-grid-4,.mc-grid-eh4{grid-template-columns:1fr}.mc-span2{grid-column:auto}}
.mc-grid label{display:flex;flex-direction:column;justify-content:space-between;gap:4px;font-size:11.5px;color:var(--muted)}
.mc-grid input,.mc-grid select{width:100%;height:32px;padding:4px 8px;font:inherit;font-size:13px;background:var(--surface);border:1px solid var(--line);border-radius:6px;color:var(--text)}
.mc-out{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;padding:10px;background:var(--surface);border:1px solid var(--line);border-radius:6px}
@media(max-width:640px){.mc-out{grid-template-columns:1fr}}
.mc-out span{display:block;font-size:11.5px;color:var(--muted)}
.mc-out strong{display:block;font-size:18px;font-variant-numeric:tabular-nums;color:var(--accent)}
.mc-out small{display:block;font-size:11.5px;color:var(--text-2)}
.mb-wrap{margin-top:10px;padding:10px 12px;background:var(--surface);border:1px solid var(--line);border-radius:6px}
.mb-cap{font-size:11px;font-weight:600;color:var(--muted);margin-bottom:8px;text-transform:uppercase;letter-spacing:.04em}
.mb-bars{display:grid;grid-template-columns:repeat(8,minmax(0,1fr));gap:6px;align-items:end}
.mb-bars-5{grid-template-columns:repeat(5,minmax(0,1fr));gap:8px}
.mb-bars-3{grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}
.mb-col{display:flex;flex-direction:column;align-items:center;gap:4px}
.mb-val{font-size:10.5px;font-variant-numeric:tabular-nums;color:var(--text-2)}
.mb-track{width:100%;height:54px;background:var(--panel2);border-radius:4px;display:flex;align-items:flex-end;overflow:hidden}
.mb-fill{width:100%;background:var(--accent);border-radius:4px 4px 0 0;transition:height .16s ease}
.mb-fill.full{background:var(--good)}
.mb-lbl{font-size:10.5px;color:var(--muted)}
.mech-catalog{margin:22px 0 6px;border:1px solid var(--line);border-radius:8px;background:var(--panel3);padding:10px 14px}
.mech-catalog>summary{cursor:pointer;font-weight:600;font-size:14px;color:var(--text);list-style:none;display:flex;align-items:center;justify-content:space-between;gap:8px}
.mech-catalog>summary::-webkit-details-marker{display:none}
.mech-catalog>summary::after{content:"▸";color:var(--muted);font-size:13px;transition:transform .12s}
.mech-catalog[open]>summary::after{transform:rotate(90deg)}
.mech-cat-body{margin-top:12px}
.mech-filter{width:100%;max-width:360px;padding:6px 10px;margin:0 0 12px;font:inherit;font-size:13px;background:var(--surface);border:1px solid var(--line);border-radius:6px;color:var(--text)}
.mech-filter:focus{outline:none;border-color:var(--accent)}
.mech-tier{margin:10px 0 14px}
.mech-tier h4{margin:0 0 7px;font-size:13px;color:var(--text)}
.mech-tier-grid{display:flex;flex-wrap:wrap;gap:6px}
.mech-chip{display:inline-flex;align-items:center;gap:4px;padding:3px 8px;border-radius:6px;font-size:12.5px;background:var(--surface);border:1px solid var(--line);color:var(--text);text-decoration:none}
.mech-chip:hover{border-color:var(--accent);color:var(--accent)}
.mech-subcat{margin-top:10px;padding:8px 10px;border:1px solid var(--line);border-radius:6px;background:var(--surface)}
.mech-subcat>summary{cursor:pointer;font-size:12.5px;color:var(--text-2);font-weight:600}
.mech-toc-fold>summary{cursor:pointer;font-size:11.5px;font-weight:700;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);list-style:none;display:flex;align-items:center;justify-content:space-between}
.mech-toc-fold>summary::-webkit-details-marker{display:none}
.mech-toc-fold>summary::after{content:"▸";font-size:12px;transition:transform .12s}
.mech-toc-fold[open]>summary::after{transform:rotate(90deg)}
.mech-toc-fold[open]>summary{margin-bottom:8px}
.mech-lang-sel{height:28px;padding:0 8px;font:inherit;font-size:12px;background:var(--plane);color:var(--text);border:1px solid var(--line);border-radius:8px;cursor:pointer}
.mech-lang-sel:hover,.mech-lang-sel:focus{outline:none;border-color:var(--accent)}
@media(max-width:900px){.mech-page .topbar-inner .menu-toggle{margin-left:auto}}
"""


def page_shell(
    *,
    lang: str,
    title: str,
    description: str,
    canonical_url: str,
    en_url: str,
    alt_urls: dict[str, str],
    md_path: str,
    style_href: str,
    og_image: str,
    has_og_card: bool,
    ld_blocks: list[dict],
    body_html: str,
    usage_tag: str,
) -> str:
    e = html_mod.escape
    html_lang = HTML_LANG_MAP.get(lang, "en")
    t = lambda k: ui_t(lang, k)
    routes_map = {code: urlsplit(u).path for code, u in alt_urls.items()}
    en_path = routes_map["en"]
    other_code = "en" if lang != "en" else "zh"
    other_href = routes_map.get(other_code, en_path)
    other_lbl = "English" if other_code == "en" else "中文"
    other_lang = HTML_LANG_MAP[other_code]
    mech_home = mechanics_path(lang)
    method_home = "/zh/method" if lang == "zh" else "/method"
    lang_options = "".join(
        f'<option value="{code}"{" selected" if code == lang else ""}>{label}</option>'
        for code, label in (
            ("en", "English"),
            ("zh", "简体中文"),
            ("tc", "繁體中文"),
            ("ja", "日本語"),
            ("ko", "한국어"),
            ("pt", "Português"),
            ("es", "Español"),
            ("ru", "Русский"),
        )
    )
    hreflang_links = "\n".join(
        f'<link rel="alternate" hreflang="{HREFLANG_MAP[code]}" href="{e(u)}">'
        for code, _, _ in MECH_LANGS
        if (u := alt_urls.get(code))
    ) + f'\n<link rel="alternate" hreflang="x-default" href="{e(en_url)}">'
    ld_html = "".join(
        f'<script type="application/ld+json">{json.dumps(b, ensure_ascii=False)}</script>\n'
        for b in ld_blocks
    )
    og_dims = '<meta property="og:image:width" content="1200">\n<meta property="og:image:height" content="630">\n' if has_og_card else ""
    tw_card = "summary_large_image" if has_og_card else "summary"
    # Match main app's wfsim-lang preference across all 8 languages while preserving ?lang=en override.
    lang_boot_js = (
        f'(function(){{try{{if(/[?&]lang=en(?:&|$)/.test(location.search))return;'
        f'var r={json.dumps(routes_map)};'
        f'var s=localStorage.getItem("wfsim-lang");'
        f'if(s==="en")return;'
        f'if(s&&r[s]){{document.documentElement.setAttribute("data-language-redirect","");location.replace(r[s]+location.hash);return;}}'
        f'var ws=navigator.languages&&navigator.languages.length?navigator.languages:[navigator.language||"en"];'
        f'for(var i=0;i<ws.length;i++){{var tag=String(ws[i]).toLowerCase();'
        f'if(tag==="en"||tag.indexOf("en-")===0)return;'
        f'var k=tag.indexOf("zh-tw")===0||tag.indexOf("zh-hk")===0||tag.indexOf("zh-mo")===0||tag.indexOf("zh-hant")===0?"tc"'
        f':(tag==="zh"||tag.indexOf("zh-")===0)?"zh":tag.slice(0,2);'
        f'if(r[k]&&k!=="en"){{document.documentElement.setAttribute("data-language-redirect","");location.replace(r[k]+location.hash);return;}}}}}}catch(e){{}}}})();'
        if lang == "en"
        else ""
    )
    chrome_js = f"""<script>(function(){{
  var tb=document.getElementById("topbar"), mt=document.getElementById("menu-toggle");
  var cm=document.getElementById("community-menu"), ct=document.getElementById("community-toggle");
  var tm=document.getElementById("tbmore"), tt=document.getElementById("tbmore-toggle");
  var ls=document.getElementById("lang-select"), th=document.getElementById("theme-toggle");
  var routes={json.dumps(routes_map)};
  function setMenu(on){{if(!tb||!mt)return;tb.classList.toggle("menu-open",on);mt.setAttribute("aria-expanded",String(on));}}
  function setComm(on){{if(!cm||!ct)return;cm.classList.toggle("open",on);ct.setAttribute("aria-expanded",String(on));}}
  function setMore(on){{if(!tm||!tt)return;tm.classList.toggle("open",on);tt.setAttribute("aria-expanded",String(on));}}
  if(mt)mt.addEventListener("click",function(ev){{ev.stopPropagation();setComm(false);setMore(false);setMenu(!tb.classList.contains("menu-open"));}});
  if(ct)ct.addEventListener("click",function(ev){{ev.stopPropagation();setMore(false);setComm(!cm.classList.contains("open"));}});
  if(tt)tt.addEventListener("click",function(ev){{ev.stopPropagation();setComm(false);setMore(!tm.classList.contains("open"));}});
  document.addEventListener("click",function(ev){{
    if(tb&&tb.classList.contains("menu-open")&&!tb.contains(ev.target))setMenu(false);
    if(cm&&cm.classList.contains("open")&&!cm.contains(ev.target))setComm(false);
    if(tm&&tm.classList.contains("open")&&!tm.contains(ev.target))setMore(false);
  }});
  document.addEventListener("keydown",function(ev){{if(ev.key==="Escape"){{setMenu(false);setComm(false);setMore(false);}}}});
  if(ls)ls.addEventListener("change",function(){{
    var raw=ls.value||"en";
    try{{localStorage.setItem("wfsim-lang",raw);}}catch(e){{}}
    var target=routes[raw]||routes.en;
    if(target&&target!==location.pathname)location.assign(target+location.hash);
  }});
  var cc=document.getElementById("clan-copy");
  if(cc)cc.addEventListener("click",function(ev){{
    ev.stopPropagation();
    var ok=function(){{cc.textContent="✓";setTimeout(function(){{cc.textContent="⧉";}},1200);}};
    if(navigator.clipboard&&navigator.clipboard.writeText)navigator.clipboard.writeText("WFSim#582").then(ok);
  }});
  document.querySelectorAll("[data-set-lang]").forEach(function(a){{
    a.addEventListener("click",function(){{try{{localStorage.setItem("wfsim-lang",a.getAttribute("data-set-lang"));}}catch(e){{}}}});
  }});
  if(th)th.addEventListener("click",function(){{
    var cur=document.documentElement.getAttribute("data-theme");
    var dark=cur?cur==="dark":!(window.matchMedia&&window.matchMedia("(prefers-color-scheme: light)").matches);
    var next=dark?"light":"dark";
    document.documentElement.setAttribute("data-theme",next);
    try{{localStorage.setItem("wfsim-theme",next);}}catch(e){{}}
  }});
  if(window.matchMedia&&window.matchMedia("(max-width:880px)").matches){{
    document.querySelectorAll(".mech-toc-fold").forEach(function(d){{d.open=false;}});
  }}
  var tocLinks=Array.prototype.slice.call(document.querySelectorAll(".mech-toc a[href^='#']"));
  if(tocLinks.length&&"IntersectionObserver" in window){{
    var byId={{}}, targets=[];
    tocLinks.forEach(function(a){{
      var id=a.getAttribute("href").slice(1), el=document.getElementById(id);
      if(el){{byId[id]=a;targets.push(el);}}
    }});
    var curActive=null;
    function setActive(id){{
      if(!byId[id]||curActive===id)return;
      curActive=id;
      tocLinks.forEach(function(a){{a.classList.toggle("active",a===byId[id]);}});
    }}
    var io=new IntersectionObserver(function(entries){{
      var vis=entries.filter(function(e){{return e.isIntersecting;}});
      if(vis.length){{
        vis.sort(function(a,b){{return a.boundingClientRect.top-b.boundingClientRect.top;}});
        setActive(vis[0].target.id);
      }}
    }},{{rootMargin:"-72px 0px -70% 0px",threshold:0}});
    targets.forEach(function(t){{io.observe(t);}});
  }}
}})();</script>"""
    return f"""<!doctype html>
<html lang="{html_lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{e(title)} | WFSim</title>
<meta name="description" content="{e(description)}">
<link rel="canonical" href="{e(canonical_url)}">
{hreflang_links}
<link rel="alternate" type="text/markdown" href="{e(md_path)}">
<meta property="og:type" content="article">
<meta property="og:site_name" content="WFSim">
<meta property="og:title" content="{e(title)} | WFSim">
<meta property="og:description" content="{e(description)}">
<meta property="og:url" content="{e(canonical_url)}">
<meta property="og:image" content="{e(og_image)}">
{og_dims}<meta name="twitter:card" content="{tw_card}">
<link rel="stylesheet" href="{e(style_href)}">
<link rel="icon" type="image/svg+xml" href="/logo.svg">
{ld_html}<style>{MECH_CSS}</style>
<script>(function(){{try{{var t=localStorage.getItem("wfsim-theme");if(t==="dark"||t==="light")document.documentElement.setAttribute("data-theme",t);}}catch(e){{}}}})();{lang_boot_js}</script>
</head>
<body class="mech-page">
<header class="topbar" id="topbar">
  <div class="topbar-inner">
    <a class="brand" href="/">WF<span>Sim</span></a>
    <button id="menu-toggle" class="ghost-btn menu-toggle" aria-expanded="false" aria-controls="topmenu" aria-label="{e(t('menu'))}" title="{e(t('menu'))}">☰</button>
    <div id="topmenu" class="topmenu">
      <nav class="topnav">
        <a class="tnav" href="/weapons">{e(t('arsenal'))}</a>
        <a class="tnav" href="/benchmark">{e(t('bench'))}</a>
        <a class="tnav sel" href="{mech_home}">{e(t('mech'))}</a>
        <a class="tnav" href="/utility/fissures">{e(t('utility'))}</a>
        <div class="tbmore tbgroup" id="community-menu">
          <button id="community-toggle" class="tnav tbmore-btn tbgroup-btn" aria-expanded="false" aria-controls="community-panel" aria-haspopup="true">{e(t('comm'))}</button>
          <div class="tbmore-panel" id="community-panel">
            <a class="tbmenu-link" href="/compute"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="2" opacity=".35"/><path d="M12 4a8 8 0 0 1 8 8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg><span class="tbl">{e(t('compute'))}</span></a>
            <a class="tbmenu-link" href="/contributors"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" d="M12 3.5l2.6 5.3 5.8.8-4.2 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"/></svg><span class="tbl">{e(t('contrib'))}</span></a>
            <a class="tbmenu-link" href="/community/projects"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><path d="M5 6h14v12H5zM9 6v12M9 10h10" fill="none" stroke="currentColor" stroke-width="1.7"/></svg><span class="tbl">{e(t('projects'))}</span></a>
            <span class="tbmenu-sep"></span>
            <span class="tbcomm"><a class="dc-link ghost-btn" href="https://discord.gg/H4BMqvYFVg" target="_blank" rel="noopener" title="Discord" aria-label="Discord"><svg viewBox="0 0 24 24" width="17" height="17" aria-hidden="true" focusable="false"><path fill="currentColor" d="M19.54 4.94A16.3 16.3 0 0 0 15.5 3.7a.06.06 0 0 0-.06.03c-.17.31-.37.72-.5 1.03a15.1 15.1 0 0 0-4.5 0 10.4 10.4 0 0 0-.51-1.03.06.06 0 0 0-.06-.03A16.26 16.26 0 0 0 5.83 4.94a.06.06 0 0 0-.03.02C3.24 8.77 2.54 12.48 2.89 16.14a.07.07 0 0 0 .03.05 16.4 16.4 0 0 0 4.94 2.5.06.06 0 0 0 .07-.02c.38-.52.72-1.07 1.01-1.64a.06.06 0 0 0-.03-.09c-.54-.2-1.05-.45-1.54-.73a.06.06 0 0 1 0-.11l.3-.24a.06.06 0 0 1 .07 0 11.7 11.7 0 0 0 9.94 0 .06.06 0 0 1 .07 0l.3.24a.06.06 0 0 1 0 .11c-.5.29-1 .53-1.55.73a.06.06 0 0 0-.03.09c.3.57.63 1.12 1 1.64a.06.06 0 0 0 .08.02 16.35 16.35 0 0 0 4.95-2.5.06.06 0 0 0 .02-.05c.42-4.23-.67-7.9-2.85-11.18a.05.05 0 0 0-.03-.02zM9.68 13.91c-.97 0-1.78-.9-1.78-2s.79-2 1.78-2c1 0 1.8.91 1.78 2 0 1.1-.79 2-1.78 2zm6.57 0c-.98 0-1.78-.9-1.78-2s.78-2 1.78-2c1 0 1.8.91 1.78 2 0 1.1-.78 2-1.78 2z"/></svg><span class="tbl">Discord</span></a></span>
            <span class="tbcomm"><a class="qq-link ghost-btn" href="https://qm.qq.com/q/uiXrMSTs8S" target="_blank" rel="noopener" title="{e(t('qq'))} — 995078378" aria-label="{e(t('qq'))}"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="currentColor" fill-rule="evenodd" d="M12 1.8c-2.9 0-5.2 2.3-5.2 5.2v1.1c0 .9-.35 1.75-.98 2.4C4.35 12 3.7 13.8 3.7 15.3c0 .85.5 1.45 1.25 1.45.5 0 .95-.25 1.25-.7.2.5.48.95.83 1.35-.95.35-1.55 1-1.55 1.75 0 1.1 1.3 1.85 2.9 1.85.95 0 1.8-.3 2.35-.75.42.06.85.09 1.27.09s.85-.03 1.27-.09c.55.45 1.4.75 2.35.75 1.6 0 2.9-.75 2.9-1.85 0-.75-.6-1.4-1.55-1.75.35-.4.63-.85.83-1.35.3.45.75.7 1.25.7.75 0 1.25-.6 1.25-1.45 0-1.5-.65-3.3-2.12-4.8-.63-.65-.98-1.5-.98-2.4V7c0-2.9-2.3-5.2-5.2-5.2zM9.05 6.35a1.15 1.55 0 1 0 2.3 0a1.15 1.55 0 1 0-2.3 0zM12.65 6.35a1.15 1.55 0 1 0 2.3 0a1.15 1.55 0 1 0-2.3 0z"/></svg><span class="tbl">{e(t('qq'))}</span></a></span>
            <span class="clan-row"><a class="tbmenu-link clan-link" href="/clan"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" d="M12 3l7 3v5.5c0 4.3-2.9 7.9-7 9.5-4.1-1.6-7-5.2-7-9.5V6z"/></svg><span>{e(t('clan'))}</span><span class="clan-name">WFSim#582</span></a><button type="button" id="clan-copy" class="qq-copy-btn" title="{e(t('copy_clan'))}">⧉</button></span>
            <a class="gh-link ghost-btn" href="https://github.com/magenie33/wfsim" target="_blank" rel="noopener" title="GitHub" aria-label="GitHub"><svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path fill="currentColor" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg><span class="tbl">GitHub</span></a>
          </div>
        </div>
      </nav>
      <div class="tblinks">
        <a class="sup-link ghost-btn" href="/support" title="{e(t('support_title'))}" aria-label="{e(t('support'))}"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="currentColor" d="M12 20.35l-1.32-1.2C6.03 14.92 3 12.17 3 8.79 3 6.03 5.16 3.87 7.92 3.87c1.56 0 3.06.72 4.04 1.86l.04.05.04-.05c.98-1.14 2.48-1.86 4.04-1.86C18.84 3.87 21 6.03 21 8.79c0 3.38-3.03 6.13-7.68 10.37l-1.32 1.19z"/></svg><span class="tbl">{e(t('support'))}</span></a>
        <div class="tbmore" id="tbmore">
          <button type="button" id="tbmore-toggle" class="ghost-btn tbmore-btn" aria-expanded="false" aria-controls="tbmore-panel" aria-haspopup="true" title="{e(t('settings'))}" aria-label="{e(t('settings'))}"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" d="M4 7h10m4 0h2M4 17h4m4 0h8M14 4.5v5M8 14.5v5"/></svg></button>
          <div class="tbmore-panel" id="tbmore-panel">
            <div class="tbmore-row">
              <span class="tbl">{e(t('language'))}</span>
              <select id="lang-select" class="dd mech-lang-sel" aria-label="Language / 语言">{lang_options}</select>
            </div>
            <div class="tbmore-row">
              <span class="tbl">{e(t('theme_row'))}</span>
              <button type="button" id="theme-toggle" class="ghost-btn" title="{e(t('theme'))}" aria-label="{e(t('theme'))}">◐</button>
            </div>
            <span class="tbmenu-sep"></span>
            <a class="dl-link ghost-btn" href="/download" title="{e(t('dl_title'))}" aria-label="{e(t('win_app'))}"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" d="M12 3.5v11m0 0-4-4m4 4 4-4M4.5 16.5v2a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-2"/></svg><span class="tbl">{e(t('win_app'))}</span></a>
          </div>
        </div>
      </div>
    </div>
  </div>
</header>
<main class="mech-wrap">
{body_html}
</main>
<footer class="footer">
  <div class="footer-inner">
    <span>{e(t('disclaimer'))}</span>
    · <a href="/weapons">{e(t('arsenal'))}</a> · <a href="{mech_home}">{e(t('mech'))}</a> · <a href="{method_home}">{e(t('method'))}</a> · <a href="{e(other_href)}" lang="{other_lang}" data-set-lang="{other_code}">{other_lbl}</a> · <a href="{e(md_path)}">Markdown</a> · <a href="/support#usage">{e(t("usage"))}</a>
  </div>
</footer>
{chrome_js}
{usage_tag}
</body>
</html>
"""


SLOT_LABELS = {
    "primary": ("Primary", "主武器"),
    "secondary": ("Secondary", "副武器"),
    "melee": ("Melee", "近战"),
    "archgun": ("Archgun", "重型枪械"),
    "sentinel": ("Companion", "同伴武器"),
    "exalted": ("Exalted", "显赫武器"),
}


def build_beam_catalog(
    root: Path,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict,
    zh_weapons: dict,
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster continuous beam table from data/weapons/."""
    zh = lang == "zh"
    roster_by_id: dict[str, dict] = {}
    for s in roster_specs:
        roster_by_id[s["id"]] = s
        for alt_id in (s.get("inherits"), s.get("transform_group")):
            if alt_id:
                roster_by_id.setdefault(alt_id, s)
    rows: list[dict] = []
    for f in sorted((root / "data" / "weapons").rglob("*.yaml")):
        d = yaml.load(f.read_text(encoding="utf-8"), Loader=YAML_LOADER)
        if not isinstance(d, dict) or not d.get("id"):
            continue
        atk = d.get("attack")
        if not isinstance(atk, dict) or atk.get("trigger") != "held":
            continue
        wid = d["id"]
        parent = d.get("transforms_from") or d.get("inherits") or wid
        target = roster_by_id.get(wid) or roster_by_id.get(parent)
        if not target:
            continue
        tid = target["id"]
        href = wiki_path_fn(target)
        icon = asset_icon_url(weapon_icons.get(wid)) or resolve_icon(target, weapon_icons)
        en_name = d.get("name") or target["name"]
        cn_name = zh_weapons.get(wid) or resolve_zh_name(target, zh_weapons) or en_name
        aliases_txt = search_aliases_for(target)
        # Keep form distinction when an alt-fire shares the base weapon's display name.
        if wid.endswith("_alt") and "(" not in en_name:
            en_name = f"{en_name} (Alt-Fire)"
            cn_name = f"{cn_name}（次要）"
        elif wid.endswith("_beam") and "(" not in en_name:
            en_name = f"{en_name} (Alt-Fire)"
            cn_name = f"{cn_name}（次要射线）"
        display = cn_name if lang != "en" else en_name
        slot = target.get("slot", "other")
        slot_lbl = SLOT_LABELS.get(slot, (slot, slot))[1 if zh else 0]
        fr = float(atk.get("fire_rate") or 0)
        ammo = float(atk.get("ammo_cost") or 0.5)
        bm = atk.get("beam") or {}
        ramp = bm.get("ramp") or {}
        floor = d.get("beam_ramp_floor")
        floor = 0.2 if floor is None else float(floor)
        rise = float(ramp.get("rise_seconds") or (0.8 if wid.startswith("panthera") else 0.6))
        first = 1.0 if floor >= 1.0 else floor + (1.0 - floor) * min(1.0, 1.0 / (fr * rise)) if fr > 0 else floor
        rows.append({
            "display": display,
            "search": f"{en_name} {cn_name} {aliases_txt} {slot_lbl}".lower(),
            "href": href,
            "icon": icon,
            "slot": slot_lbl,
            "fr": fr,
            "ammo": ammo,
            "floor": floor,
            "first": first,
        })
    rows.sort(key=lambda r: (r["slot"], r["display"].lower()))

    e = html_mod.escape
    tr_html = []
    md_rows = [
        "",
        "## " + ("附录：全站持续型射线武器完整索引" if zh else "Appendix: Complete Continuous Beam Weapon Index"),
        "",
        "| " + ("武器 | 槽位 | 基础射速 | 每跳弹耗 | 基础下限 → 基础首跳" if zh else "Weapon | Slot | Base FR | Ammo/Tick | Base Floor → Base Tick 1") + " |",
        "| --- | :---: | :---: | :---: | :---: |",
    ]
    for r in rows:
        img = f'<img class="wicon" src="{r["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if r["icon"] else ""
        floor_txt = "100%" if r["floor"] >= 1.0 else f"{r['floor']*100:.0f}% → {r['first']*100:.1f}%"
        tr_html.append(
            f'<tr data-k="{e(r["search"])}">'
            f'<td><a class="wlink" href="{r["href"]}">{img}<span>{e(r["display"])}</span></a></td>'
            f'<td style="text-align:center">{e(r["slot"])}</td>'
            f'<td style="text-align:center">{r["fr"]:g}</td>'
            f'<td style="text-align:center">{r["ammo"]:g}</td>'
            f'<td style="text-align:center">{floor_txt}</td></tr>'
        )
        md_rows.append(
            f"| [{r['display']}]({site_url}{r['href']}) | {r['slot']} | {r['fr']:g} | {r['ammo']:g} | {floor_txt} |"
        )

    title = f"展开查看全部 {len(rows)} 个持续型射线形态索引（自动同步自 WFSim 武器数据）" if zh else f"Complete Continuous Beam Weapon Index ({len(rows)} modes, generated from WFSim data)"
    ph = "搜索武器名称或槽位…" if zh else "Filter by weapon name or slot…"
    hdr = ("武器", "槽位", "基础射速", "每跳弹耗", "基础下限 → 基础首跳") if zh else ("Weapon", "Slot", "Base FR", "Ammo/Tick", "Base Floor → Tick 1")
    html = f"""<details class="mech-catalog" id="full-beam-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="beam">
<div class="mech-table-wrap"><table class="mech-table"><thead><tr><th>{hdr[0]}</th><th style="text-align:center">{hdr[1]}</th><th style="text-align:center">{hdr[2]}</th><th style="text-align:center">{hdr[3]}</th><th style="text-align:center">{hdr[4]}</th></tr></thead><tbody data-cat-rows="beam">{"".join(tr_html)}</tbody></table></div>
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="beam"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-cat-rows="beam"] tr').forEach(function(tr){{
      tr.style.display=!q||tr.getAttribute("data-k").indexOf(q)!==-1?"":"none";
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_rows) + "\n"


def build_weakness_catalog(
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict,
    zh_weapons: dict,
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster native weakpoint (W) tier index from data/weapons/."""
    zh = lang == "zh"
    tiers: dict[float, list[dict]] = {}
    melee_list: list[dict] = []
    for s in roster_specs:
        wb = s.get("weakness_bonus")
        if wb is None:
            continue
        w = round(float(wb), 2)
        wid = s["id"]
        en_name = s["name"]
        cn_name = resolve_zh_name(s, zh_weapons) or en_name
        aliases_txt = search_aliases_for(s)
        item = {
            "display": cn_name if lang != "en" else en_name,
            "search": f"{en_name} {cn_name} {aliases_txt} w={w}".lower(),
            "href": wiki_path_fn(s),
            "icon": resolve_icon(s, weapon_icons),
        }
        if s.get("slot") == "melee" and w == 0.0:
            melee_list.append(item)
        else:
            tiers.setdefault(w, []).append(item)

    e = html_mod.escape
    firearm_total = sum(len(v) for v in tiers.values())
    melee_list.sort(key=lambda x: x["display"].lower())
    blocks_html: list[str] = []
    md_lines = [
        "",
        "## " + ("附录：全站武器原生弱点加成 W 完整索引" if zh else "Appendix: Complete Weapon Native Weakpoint (W) Index"),
        "",
    ]

    for w in sorted(tiers.keys()):
        items = sorted(tiers[w], key=lambda x: x["display"].lower())
        net = 2.0 / (1.0 + w)
        if zh:
            heading = f"W = {w:.1f}（常规人形净倍率 {net:.2f}× · {len(items)} 把非近战武器" + (f" + 全部 {len(melee_list)} 把近战" if w == 0.0 else "") + "）"
        else:
            heading = f"W = {w:.1f} (Humanoid net {net:.2f}× · {len(items)} non-melee" + (f" + all {len(melee_list)} melee" if w == 0.0 else "") + ")"
        chips = "".join(
            f'<a class="mech-chip" data-k="{e(it["search"])}" href="{it["href"]}">'
            + (f'<img class="wicon" src="{it["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if it["icon"] else "")
            + f'<span>{e(it["display"])}</span></a>'
            for it in items
        )
        sub = ""
        if w == 0.0 and melee_list:
            m_chips = "".join(
                f'<a class="mech-chip" data-k="{e(it["search"])}" href="{it["href"]}">'
                + (f'<img class="wicon" src="{it["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if it["icon"] else "")
                + f'<span>{e(it["display"])}</span></a>'
                for it in melee_list
            )
            m_lbl = f"展开全部 {len(melee_list)} 把近战武器（全部为 W = 0.0）" if zh else f"Show all {len(melee_list)} melee weapons (all W = 0.0)"
            sub = f'<details class="mech-subcat" data-melee-sub><summary>{m_lbl}</summary><div class="mech-tier-grid" style="margin-top:8px">{m_chips}</div></details>'
        blocks_html.append(f'<div class="mech-tier" data-w-tier><h4>{heading}</h4><div class="mech-tier-grid">{chips}</div>{sub}</div>')
        md_lines.append(f"### {heading}")
        md_lines.append("")
        md_lines.append(", ".join(f"[{it['display']}]({site_url}{it['href']})" for it in items))
        md_lines.append("")

    title = (
        f"展开查看全站武器原生弱点 W 完整索引（{firearm_total} 把非近战 + {len(melee_list)} 把近战，自动同步自 WFSim 数据）"
        if zh
        else f"Complete Weapon Native Weakpoint (W) Index ({firearm_total} non-melee + {len(melee_list)} melee, generated from WFSim data)"
    )
    ph = "输入任意中英文武器名快速查 W 档位…" if zh else "Filter any weapon name to look up its W tier…"
    html = f"""<details class="mech-catalog" id="full-weakness-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="weakness">
{"".join(blocks_html)}
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="weakness"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-w-tier]').forEach(function(tier){{
      var any=false;
      tier.querySelectorAll('.mech-chip').forEach(function(a){{
        var ok=!q||a.getAttribute("data-k").indexOf(q)!==-1;
        a.style.display=ok?"":"none";
        if(ok)any=true;
      }});
      tier.style.display=any?"":"none";
      var sub=tier.querySelector('[data-melee-sub]');
      if(sub&&q){{
        var mHit=false;
        sub.querySelectorAll('.mech-chip').forEach(function(a){{if(a.style.display!=="none")mHit=true;}});
        sub.open=mHit;
      }}
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_lines) + "\n"


def build_extra_hit_catalog(
    root: Path,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict,
    zh_weapons: dict,
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster hidden IPS panel index from docs/mechanics/extra_hit_reads.yaml."""
    zh = lang == "zh"
    roster_by_id: dict[str, dict] = {}
    for s in roster_specs:
        roster_by_id[s["id"]] = s
        for alt_id in (s.get("inherits"), s.get("transform_group")):
            if alt_id:
                roster_by_id.setdefault(alt_id, s)
    raw = yaml.load((root / "docs" / "mechanics" / "extra_hit_reads.yaml").read_text(encoding="utf-8"), Loader=YAML_LOADER)
    entries = raw.get("entries", []) if isinstance(raw, dict) else []

    mode_labels = {
        "base": ("Base", "普通"),
        "incarnon": ("Incarnon", "灵化"),
        "incarnon_radial": ("Incarnon Explosion", "灵化爆炸"),
        "alt_fire": ("Alt-Fire", "次要"),
        "charged": ("Charged", "蓄力"),
        "radial": ("Explosion", "爆炸"),
        "semi_auto": ("Semi-Auto", "半自动"),
        "throw": ("Throw", "投掷"),
        "aimed": ("Aimed", "瞄准"),
        "cold": ("Cold Quill", "冰镖"),
        "electricity": ("Electric Quill", "电镖"),
        "heat": ("Heat Quill", "火镖"),
    }
    cat_order = [
        ("custom", "Custom Inherited Hidden IPS", "自定义继承隐藏占比"),
        ("pure_impact", "Pure Impact (100% / 0% / 0%)", "纯冲击（100% / 0% / 0%）"),
        ("zero", "Pure Elemental — 0% Physical (0% / 0% / 0%)", "纯元素零物理（0% / 0% / 0%）"),
        ("pure_slash", "Pure Slash (0% / 0% / 100%)", "纯切割（0% / 0% / 100%）"),
        ("pure_puncture", "Pure Puncture (0% / 100% / 0%)", "纯穿刺（0% / 100% / 0%）"),
        ("even", "Default Equal Thirds (33.3% / 33.3% / 33.3%)", "默认三等分模板（33.3% / 33.3% / 33.3%）"),
    ]

    def fmt_ips(triple: list[float]) -> str:
        return " / ".join(f"{v * 100:.1f}%".replace(".0%", "%") for v in triple)

    grouped: dict[str, list[dict]] = {k: [] for k, _, _ in cat_order}
    distinct_weapons: set[str] = set()
    for ent in entries:
        wid = ent["weapon_id"]
        target = roster_by_id.get(wid)
        if not target:
            continue
        distinct_weapons.add(wid)
        href = wiki_path_fn(target)
        icon = asset_icon_url(weapon_icons.get(wid)) or resolve_icon(target, weapon_icons)
        en_name = target["name"]
        cn_name = zh_weapons.get(wid) or resolve_zh_name(target, zh_weapons) or en_name
        aliases_txt = search_aliases_for(target)
        mode_key = ent.get("mode")
        mode_en, mode_zh = mode_labels.get(mode_key, (mode_key or "—", mode_key or "—")) if mode_key else ("—", "—")
        slot = ent.get("slot") or target.get("slot", "primary")
        slot_lbl = SLOT_LABELS.get(slot, (slot, slot))[1 if zh else 0]
        cat_k = ent.get("category", "custom")
        grouped.setdefault(cat_k, []).append({
            "display": cn_name if lang != "en" else en_name,
            "mode": mode_zh if zh else mode_en,
            "slot": slot_lbl,
            "href": href,
            "icon": icon,
            "card": fmt_ips(ent["card_ips"]),
            "hidden": fmt_ips(ent["hidden_ips"]),
            "search": f"{en_name} {cn_name} {aliases_txt} {mode_en} {mode_zh} {slot_lbl} {cat_k}".lower(),
        })

    e = html_mod.escape
    total_modes = sum(len(v) for v in grouped.values())
    hdr = (
        ("武器", "形态", "槽位", "卡面物理 (冲/穿/切)", "隐藏读取 (冲/穿/切)")
        if zh
        else ("Weapon", "Mode", "Slot", "Card IPS (I/P/S)", "Hidden IPS (I/P/S)")
    )
    sections_html: list[str] = []
    md_lines = [
        "",
        "## " + ("附录：全武器隐藏物理面板错位完整索引" if zh else "Appendix: Complete Weapon Hidden Physical Panel Index"),
        "",
    ]

    for cat_k, en_lbl, zh_lbl in cat_order:
        rows = sorted(grouped.get(cat_k, []), key=lambda r: (r["display"].lower(), r["mode"]))
        if not rows:
            continue
        heading = f"{zh_lbl if zh else en_lbl}（{len(rows)}）" if zh else f"{en_lbl} ({len(rows)})"
        tr_html = []
        md_lines.append(f"### {heading}")
        md_lines.append("")
        md_lines.append(f"| {hdr[0]} | {hdr[1]} | {hdr[2]} | {hdr[3]} | {hdr[4]} |")
        md_lines.append("| --- | :---: | :---: | :---: | :---: |")
        for r in rows:
            img = f'<img class="wicon" src="{r["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if r["icon"] else ""
            tr_html.append(
                f'<tr data-k="{e(r["search"])}">'
                f'<td><a class="wlink" href="{r["href"]}">{img}<span>{e(r["display"])}</span></a></td>'
                f'<td style="text-align:center">{e(r["mode"])}</td>'
                f'<td style="text-align:center">{e(r["slot"])}</td>'
                f'<td style="text-align:center">{e(r["card"])}</td>'
                f'<td style="text-align:center"><strong>{e(r["hidden"])}</strong></td></tr>'
            )
            md_lines.append(f"| [{r['display']}]({site_url}{r['href']}) | {r['mode']} | {r['slot']} | {r['card']} | {r['hidden']} |")
        md_lines.append("")
        table = (
            f'<div class="mech-table-wrap"><table class="mech-table"><thead><tr>'
            f'<th>{hdr[0]}</th><th style="text-align:center">{hdr[1]}</th><th style="text-align:center">{hdr[2]}</th>'
            f'<th style="text-align:center">{hdr[3]}</th><th style="text-align:center">{hdr[4]}</th>'
            f'</tr></thead><tbody>{"".join(tr_html)}</tbody></table></div>'
        )
        if cat_k == "even":
            sub_lbl = f"展开全部 {len(rows)} 个默认三等分（33.3% / 33.3% / 33.3%）形态" if zh else f"Show all {len(rows)} default equal-thirds (33.3% / 33.3% / 33.3%) modes"
            sections_html.append(
                f'<div class="mech-tier" data-eh-group><details class="mech-subcat" data-eh-even><summary>{sub_lbl}</summary>{table}</details></div>'
            )
        else:
            sections_html.append(f'<div class="mech-tier" data-eh-group><h4>{e(heading)}</h4>{table}</div>')

    title = (
        f"展开查看全部 {total_modes} 个隐藏物理面板错位形态（覆盖 {len(distinct_weapons)} 把武器）"
        if zh
        else f"Complete Hidden Physical Panel Mismatch Index ({total_modes} modes across {len(distinct_weapons)} weapons)"
    )
    ph = "搜索中英文武器名、形态或槽位…" if zh else "Filter by weapon name, mode, or slot…"
    html = f"""<details class="mech-catalog" id="full-extra-hit-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="extra-hit">
{"".join(sections_html)}
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="extra-hit"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-eh-group]').forEach(function(grp){{
      var any=false;
      grp.querySelectorAll('tbody tr').forEach(function(tr){{
        var ok=!q||tr.getAttribute("data-k").indexOf(q)!==-1;
        tr.style.display=ok?"":"none";
        if(ok)any=true;
      }});
      grp.style.display=any?"":"none";
      var sub=grp.querySelector('[data-eh-even]');
      if(sub&&q){{sub.open=any;}}
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_lines) + "\n"


def build_multishot_catalog(
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict[str, str],
    loc_weapons: dict[str, str],
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster special multishot index directly from verified data."""
    zh = lang == "zh"
    roster_by_id: dict[str, dict] = {}
    for s in roster_specs:
        roster_by_id[s["id"]] = s
        for alt_id in (s.get("inherits"), s.get("transform_group")):
            if alt_id:
                roster_by_id.setdefault(alt_id, s)

    # (group_key, weapon_id, mode_en, mode_zh, rule_en, rule_zh)
    records = [
        # 1. Asymmetric MultiShotProjectileType (4 weapons / 5 forms)
        ("asym", "latron_prime", "Incarnon Form", "灵化形态",
         "Pellet #1: 50+140, 44%/3.4×/30% → #2+: 50+80 (-42.9% AoE), 32%/3.0×/24%",
         "第 1 颗 50+140（44%/3.4×/30%）→ 第 #2+ 颗退化为 50+80（-42.9% 爆）、32%/3.0×/24%"),
        ("asym", "tenet_detron", "Primary Fire", "主射（非齐射）",
         "Pellets #1–#10: 26 Rad, 18%/2.0×, 26–52 m → #11+: 40 Rad (+53.8%), 4%/1.5×, 13–26 m (Mag Burst unaffected)",
         "第 #1–#10 颗 26 辐射（18%/2.0×、26–52 m）→ 第 #11+ 颗 40 辐射（+53.8%）、4%/1.5×、13–26 m（次要齐射不受影响）"),
        ("asym", "kuva_grattler", "Atmosphere", "大气层",
         "Pellet #1: 27% CC / 27% SC → #2+: 25% CC / 25% SC (same 140+235 damage)",
         "第 1 颗 27% 暴/触 → 第 #2+ 颗微降至 25% 暴/触（140+235 伤害相同）"),
        ("asym", "kuva_grattler", "Archwing", "空战",
         "Pellet #1: 50+155 (27%/2.1×) → #2+: 100+205 (+48.8% base!, 25%/2.0×)",
         "第 1 颗 50+155（27%/2.1×）→ 第 #2+ 颗反涨至 100+205（基伤 +48.8%！25%/2.0×）"),
        ("asym", "grattler", "Archwing", "空战",
         "Pellet #1: 225+310 → #2+: 100+205 (-43.0% base; Atmosphere unaffected)",
         "第 1 颗 225+310 → 第 #2+ 颗缩水至 100+205（-43.0%；大气层不受影响）"),
        # 2. Multishot -> Damage conversion
        ("dmg", "arbucep", "Atmosphere & Archwing", "大气层与空战",
         "Fixed 6 missiles; exact (1+MS) multiplier on direct, explosion & DoT base; 1× status frequency",
         "恒定 6 枚导弹；直击、爆炸与 DoT 基底精确乘 (1+多重%)；单弹触发频率不变"),
        ("dmg", "vondar", "Primary & Alt-Fire", "主射与次要追踪弹",
         "Fixed 6 projectiles; exact (1+MS) multiplier on direct & DoT base; 1× status frequency & gauge hits",
         "恒定 6 发；直击与 DoT 基底精确乘 (1+多重%)；不增加异常触发与充能命中数"),
        # 3. No-multishot hitscan AoEs & whole attacks
        ("noms", "zylok_prime", "Incarnon Form", "灵化形态",
         "500 direct (M×) + 700 Heat blast (fixed 1× / pull; -40.7% eff. at M=3.3)",
         "500 直击吃多重 + 700 火焰爆炸固定每枪 1 次（3.3 多重效率 -40.7%）"),
        ("noms", "zylok", "Incarnon Form", "灵化形态",
         "400 direct (M×) + 600 Heat blast (fixed 1× / pull)",
         "400 直击吃多重 + 600 火焰爆炸固定每枪 1 次"),
        ("noms", "braton_prime", "Incarnon Form", "灵化形态",
         "70 direct (M×) + 70 Heat blast (fixed 1× / pull, M41 calibrated)",
         "70 直击吃多重 + 70 火焰爆炸固定每枪 1 次（实测校准）"),
        ("noms", "braton_vandal", "Incarnon Form", "灵化形态",
         "65 direct (M×) + 65 Heat blast (fixed 1× / pull)",
         "65 直击吃多重 + 65 火焰爆炸固定每枪 1 次"),
        ("noms", "braton", "Incarnon Form", "灵化形态",
         "50 direct (M×) + 50 Heat blast (fixed 1× / pull)",
         "50 直击吃多重 + 50 火焰爆炸固定每枪 1 次"),
        ("noms", "mk1_braton", "Incarnon Form", "灵化形态",
         "50 direct (M×) + 50 Heat blast (fixed 1× / pull)",
         "50 直击吃多重 + 50 火焰爆炸固定每枪 1 次"),
        ("noms", "burston_prime", "Incarnon Form", "灵化形态",
         "13 direct (M×) + 13 Heat blast (fixed 1× / pull)",
         "13 直击吃多重 + 13 火焰爆炸固定每枪 1 次"),
        ("noms", "burston", "Incarnon Form", "灵化形态",
         "3 direct (M×) + 3 Heat blast (fixed 1× / pull)",
         "3 直击吃多重 + 3 火焰爆炸固定每枪 1 次"),
        ("noms", "trumna_prime", "Primary Fire", "主射",
         "85 direct (M×) + 50 Heat blast (fixed 1× / pull)",
         "85 直击吃多重 + 50 火焰爆炸固定每枪 1 次"),
        ("noms", "trumna", "Primary Fire", "主射",
         "82 direct (M×) + 50 Heat blast (fixed 1× / pull)",
         "82 直击吃多重 + 50 火焰爆炸固定每枪 1 次"),
        ("noms", "opticor_vandal", "Charged & Quick", "蓄力与速射",
         "400/160 direct (M×) + 200/80 Magnetic blast (fixed 1× / pull)",
         "400/160 直击吃多重 + 200/80 磁力爆炸固定每枪 1 次"),
        ("noms", "opticor", "Charged & Quick", "蓄力与速射",
         "1000/400 direct (M×) + 400/160 Magnetic blast (fixed 1× / pull)",
         "1000/400 直击吃多重 + 400/160 磁力爆炸固定每枪 1 次"),
        ("noms", "ambassador", "Charged Shot", "蓄力模式",
         "600 direct (M×) + 800 Electricity blast (fixed 1× / pull)",
         "600 直击吃多重 + 800 电击爆炸固定每枪 1 次"),
        ("noms", "battacor", "Charged Shot", "蓄力射线",
         "624 direct (M×) + 624 Radiation blast (fixed 1× / pull)",
         "624 直击吃多重 + 624 辐射爆炸固定每枪 1 次"),
        ("noms", "ferrox", "Thrown Spear", "投掷矛枪",
         "Whole thrown attack ignores multishot (takes_multishot: false)",
         "整段投掷攻击完全不吃多重"),
        ("noms", "tenet_ferrox", "Thrown Spear", "投掷矛枪",
         "Whole thrown attack ignores multishot (takes_multishot: false)",
         "整段投掷攻击完全不吃多重"),
        ("noms", "scourge", "Thrown Spear", "投掷矛枪",
         "Whole thrown attack ignores multishot (takes_multishot: false)",
         "整段投掷攻击完全不吃多重"),
        ("noms", "scourge_prime", "Thrown Spear", "投掷矛枪",
         "Whole thrown attack ignores multishot (takes_multishot: false)",
         "整段投掷攻击完全不吃多重"),
        ("noms", "enkaus", "Alt-Fire", "次要模式",
         "Whole alt-fire attack & radial ignore multishot",
         "整段次要与爆炸完全不吃多重"),
        # 4. Non-proportional: center beam, single orb, blob cap
        ("nonprop", "phantasma_prime", "Primary Beam", "主射射线",
         "Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS)",
         "中心 1 束锁死，5 外圈吃多重：1 + 5 × (1 + 多重%)"),
        ("nonprop", "phantasma", "Primary Beam", "主射射线",
         "Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS)",
         "中心 1 束锁死，5 外圈吃多重：1 + 5 × (1 + 多重%)"),
        ("nonprop", "phage", "Primary Beam", "主射射线",
         "Center 1 beam fixed; 6 outer beams scale: 1 + 6 × (1 + MS)",
         "中心 1 束锁死，6 外圈吃多重：1 + 6 × (1 + 多重%)"),
        ("nonprop", "grimoire", "Alt-Fire Orb", "次要电球",
         "Always 1 orb & 1× final blast; pulse chains to floor(3 × M) bodies at 100% damage",
         "永远 1 颗电球与 1× 终爆；单跳无衰减连锁 floor(3 × M) 名敌人"),
        ("nonprop", "stug", "Base & Incarnon", "普通与灵化",
         "Single-pull stacks past cap (10 base / 5 Incarnon) are discarded and wait 1.5 s fuse",
         "单发溢出堆叠帽（普通 10 / 灵化 5）时丢弃余层且仍等待 1.5 秒引信"),
    ]
    vfx_only_ids = [
        ("kuva_bramma", "Primary", "主射"),
        ("drakgoon", "Primary & Charged", "主射与蓄力"),
        ("mutalist_cernos", "Primary & Charged", "主射与蓄力"),
        ("bubonico", "Primary", "主射"),
        ("coda_bubonico", "Primary", "主射"),
        ("paracyst", "Primary", "主射"),
        ("basmu", "Primary", "主射"),
        ("shedu", "Primary", "主射"),
        ("nataruk", "Charged", "蓄力"),
        ("alternox", "Primary", "主射"),
        ("alternox_prime", "Primary", "主射"),
        ("panthera_prime", "Primary", "主射"),
        ("phantasma", "Alt-Fire", "次要"),
        ("phantasma_prime", "Alt-Fire", "次要"),
        ("latron", "Incarnon Form", "灵化形态"),
        ("detron", "Primary", "主射"),
        ("mara_detron", "Primary", "主射"),
        ("kulstar", "Primary", "主射"),
        ("hystrix", "All 4 Quills", "全 4 镖"),
        ("hystrix_prime", "All 4 Quills", "全 4 镖"),
        ("kompressa", "Primary", "主射"),
        ("kompressa_prime", "Primary", "主射"),
        ("laetum", "Incarnon Form", "灵化形态"),
    ]
    for wid, me, mz in vfx_only_ids:
        records.append((
            "vfx", wid, me, mz,
            "VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats",
            "仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致",
        ))

    cat_order = [
        ("asym", "Asymmetric MultiShotProjectileType (4 Weapons / 5 Forms)", "异构多重弹头 MultiShotProjectileType（4 把武器 / 5 形态）"),
        ("dmg", "Multishot-to-Damage Conversion (2 Weapons)", "多重转连续直伤（2 把武器）"),
        ("noms", "No-Multishot Explosions & Attacks — takes_multishot: false", "不吃多重的爆炸与特殊攻击（takes_multishot: false）"),
        ("nonprop", "Unscaled Center Beam, Single Orb & Blob Caps", "中心主射线锁死、单电球与黏液帽"),
        ("vfx", "Verified VFX-Only MultiShotProjectileType Clones (23 Weapons — Identical Stats)", "已核验纯减特效克隆（23 把武器 — 数值完全一致）"),
    ]

    grouped: dict[str, list[dict]] = {k: [] for k, _, _ in cat_order}
    distinct_weapons: set[str] = set()
    for gk, wid, me, mz, re_en, re_zh in records:
        target = roster_by_id.get(wid)
        if not target:
            continue
        distinct_weapons.add(wid)
        href = wiki_path_fn(target)
        icon = asset_icon_url(weapon_icons.get(wid)) or resolve_icon(target, weapon_icons)
        en_name = target["name"]
        loc_name = loc_weapons.get(wid) or resolve_zh_name(target, loc_weapons) or en_name
        aliases_txt = search_aliases_for(target)
        grouped[gk].append({
            "display": loc_name if lang != "en" else en_name,
            "mode": mz if zh else me,
            "rule": re_zh if zh else re_en,
            "href": href,
            "icon": icon,
            "search": f"{en_name} {loc_name} {aliases_txt} {me} {mz} {re_en} {re_zh} {gk}".lower(),
        })

    e = html_mod.escape
    total_rows = sum(len(v) for v in grouped.values())
    hdr = ("武器", "形态 / 部署", "特殊多重规则") if zh else ("Weapon", "Mode / Deployment", "Special Multishot Behavior")
    sections_html: list[str] = []
    md_lines = [
        "",
        "## " + ("附录：全武器特殊多重与减特效克隆完整索引" if zh else "Appendix: Complete Special Multishot & VFX-Clone Weapon Index"),
        "",
    ]

    for gk, en_lbl, zh_lbl in cat_order:
        rows = grouped.get(gk, [])
        if not rows:
            continue
        heading = f"{zh_lbl if zh else en_lbl}（{len(rows)}）" if zh else f"{en_lbl} ({len(rows)})"
        tr_html = []
        md_lines.append(f"### {heading}")
        md_lines.append("")
        md_lines.append(f"| {hdr[0]} | {hdr[1]} | {hdr[2]} |")
        md_lines.append("| --- | :---: | --- |")
        for r in rows:
            img = f'<img class="wicon" src="{r["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if r["icon"] else ""
            tr_html.append(
                f'<tr data-k="{e(r["search"])}">'
                f'<td><a class="wlink" href="{r["href"]}">{img}<span>{e(r["display"])}</span></a></td>'
                f'<td style="text-align:center">{e(r["mode"])}</td>'
                f'<td>{e(r["rule"])}</td></tr>'
            )
            md_lines.append(f"| [{r['display']}]({site_url}{r['href']}) | {r['mode']} | {r['rule']} |")
        md_lines.append("")
        table = (
            f'<div class="mech-table-wrap"><table class="mech-table"><thead><tr>'
            f'<th>{hdr[0]}</th><th style="text-align:center">{hdr[1]}</th><th>{hdr[2]}</th>'
            f'</tr></thead><tbody>{"".join(tr_html)}</tbody></table></div>'
        )
        if gk == "vfx":
            sub_lbl = f"展开全部 {len(rows)} 把已核验“仅减特效、数值完全一致”武器" if zh else f"Show all {len(rows)} verified VFX-only clones (zero stat change)"
            sections_html.append(
                f'<div class="mech-tier" data-ms-group><details class="mech-subcat" data-ms-vfx><summary>{sub_lbl}</summary>{table}</details></div>'
            )
        else:
            sections_html.append(f'<div class="mech-tier" data-ms-group><h4>{e(heading)}</h4>{table}</div>')

    title = (
        f"展开查看全部 {total_rows} 条特殊多重与减特效克隆核验索引（覆盖 {len(distinct_weapons)} 把武器）"
        if zh
        else f"Complete Special Multishot & VFX-Clone Index ({total_rows} entries across {len(distinct_weapons)} weapons)"
    )
    ph = "搜索中英文武器名、形态或机制关键词…" if zh else "Filter by weapon name, mode, or mechanic…"
    html = f"""<details class="mech-catalog" id="full-multishot-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="multishot">
{"".join(sections_html)}
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="multishot"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-ms-group]').forEach(function(grp){{
      var any=false;
      grp.querySelectorAll('tbody tr').forEach(function(tr){{
        var ok=!q||tr.getAttribute("data-k").indexOf(q)!==-1;
        tr.style.display=ok?"":"none";
        if(ok)any=true;
      }});
      grp.style.display=any?"":"none";
      var sub=grp.querySelector('[data-ms-vfx]');
      if(sub&&q){{sub.open=any;}}
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_lines) + "\n"


def article_usage_tag(lang: str, section: str, release: str, slug: str = "") -> str:
    subject = re.sub(r"[^a-z0-9_]", "_", f"{section}_{slug}")[:64] if slug else section
    return (f'<script defer src="/article-usage.js" data-lang="{html_mod.escape(lang, quote=True)}" '
            f'data-route="{section}" data-view="{html_mod.escape(subject, quote=True)}" '
            f'data-release="{html_mod.escape(release, quote=True)}"></script>')


def article_usage_script(root: Path) -> str:
    source = (root / "web/src/static/app/07-usage.js").read_text(encoding="utf-8")
    common, marker, _ = source.partition("// ---- Application instrumentation")
    if not marker:
        raise ValueError("missing application instrumentation boundary")
    return """(() => {
const {lang: LANG, release: RELEASE_ID, route, view} = document.currentScript.dataset;
""" + common + """
function countView() {
  if (document.prerendering || document.visibilityState !== "visible") return;
  document.removeEventListener("visibilitychange", countView);
  document.removeEventListener("prerenderingchange", countView);
  if (!document.documentElement.hasAttribute("data-language-redirect")) usageSend("app.view", view, undefined, route);
}
document.addEventListener("visibilitychange", countView);
document.addEventListener("prerenderingchange", countView);
countView();
})();
"""


def mechanics_path(lang: str) -> str:
    return "/mechanics" if lang == "en" else f"/{lang}/mechanics"


def ship_mechanics(
    root: Path,
    app_dir: Path,
    site_url: str,
    style_href: str,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    put_fn: Callable[[Path, str], None],
    og_card_fn: Callable[[Path, str, str | None, str, str], bool] | None = None,
    release: str = "dev",
) -> tuple[list[str], list[dict]]:
    """Build /mechanics and /<lang>/mechanics index + article pages and .md twins."""
    put_fn(app_dir / "article-usage.js", article_usage_script(root))
    cat = load_catalog(root)
    locale_metas = load_locale_metas(root)
    locale_weapons = load_locale_weapon_names(root)
    linkers = build_weapon_linkers(root, roster_specs, wiki_path_fn, locale_weapons=locale_weapons)
    assets_raw = yaml.load((root / "data" / "assets.yaml").read_text(encoding="utf-8"), Loader=YAML_LOADER)
    weapon_icons = assets_raw.get("weapons", {}) if isinstance(assets_raw, dict) else {}
    articles = cat["articles"]
    urls: list[str] = []
    meta_entries: list[dict] = []

    def resolve_art_loc(art: dict, code: str) -> tuple[dict, Path, bool]:
        """Return (loc_meta, source_path, is_english_fallback) for an article & locale."""
        slug = art["slug"]
        en_loc = art["en"]
        en_src = root / "docs" / "mechanics" / en_loc["source"]
        if code == "en":
            return en_loc, en_src, False
        loc = dict(art.get(code) or {})
        extra = locale_metas.get(code, {}).get(slug)
        if isinstance(extra, dict):
            loc.update(extra)
        src_rel = loc.get("source") or f"{code}/{slug}.md"
        src_path = root / "docs" / "mechanics" / src_rel
        if src_path.exists() and loc.get("title"):
            return loc, src_path, False
        # Guaranteed English fallback when a locale translation does not exist yet.
        merged = dict(en_loc)
        merged.update({k: v for k, v in loc.items() if v})
        return merged, en_src, True

    # Pre-resolve every (slug, lang) so hreflang clusters and Related Mechanics cards are exact.
    resolved: dict[tuple[str, str], tuple[dict, Path, bool]] = {
        (art["slug"], code): resolve_art_loc(art, code)
        for art in articles
        for code in LANG_CODES
    }

    for lang in LANG_CODES:
        prefix = mechanics_path(lang)
        idx_meta = cat["index"].get(lang) or cat["index"]["en"]
        w_names = locale_weapons.get(lang, {})
        t = lambda k: ui_t(lang, k)
        cards_html: list[str] = []
        idx_md_lines = [
            f"# {idx_meta['title']}",
            "",
            idx_meta["description"],
            "",
        ]
        for art in articles:
            slug = art["slug"]
            loc, src_path, is_fallback = resolved[(slug, lang)]
            art_path = f"{prefix}/{slug}"
            en_art_url = f"{site_url}/mechanics/{slug}"
            art_url = f"{site_url}{art_path}"
            canonical_url = en_art_url if is_fallback else art_url
            md_twin_path = f"{art_path}.md"
            art_alt_urls = {
                code: f"{site_url}{mechanics_path(code)}/{slug}"
                for code in LANG_CODES
                if code == "en" or not resolved[(slug, code)][2]
            }

            raw_md = src_path.read_text(encoding="utf-8")
            render_lang = "en" if is_fallback else lang
            cat_html, cat_md = "", ""
            if art.get("catalog") == "beam-roster":
                cat_html, cat_md = build_beam_catalog(
                    root, roster_specs, wiki_path_fn, weapon_icons, w_names, lang, site_url
                )
            elif art.get("catalog") == "weakness-tiers":
                cat_html, cat_md = build_weakness_catalog(
                    roster_specs, wiki_path_fn, weapon_icons, w_names, lang, site_url
                )
            elif art.get("catalog") == "extra-hit-reads":
                cat_html, cat_md = build_extra_hit_catalog(
                    root, roster_specs, wiki_path_fn, weapon_icons, w_names, lang, site_url
                )
            elif art.get("catalog") == "multishot-roster":
                cat_html, cat_md = build_multishot_catalog(
                    roster_specs, wiki_path_fn, weapon_icons, w_names, lang, site_url
                )
            alt_art_url = f"{site_url}{mechanics_path('zh')}/{slug}" if lang == "en" else en_art_url
            calc_anchors = {
                "beam-ramp": "#beam-calculator",
                "magnetic-break": "#magnetic-calculator",
                "extra-hit": "#extra-hit-calculator",
                "multishot-asymmetry": "#multishot-calculator",
            }
            calc_anchor = calc_anchors.get(art.get("widget"), "")
            calc_md_part = f" | Simulator: {art_url}{calc_anchor}" if calc_anchor else ""
            reuse_path = "/reuse" if lang == "en" else f"/{lang}/reuse"
            md_meta_hdr = (
                f"> 出处：WFSim 机制百科 | 原文：{art_url}{calc_md_part} | 更新：{art['updated']} | English：{alt_art_url} | 引用说明：{site_url}{reuse_path}\n\n"
                if lang == "zh"
                else f"> Source: WFSim Mechanics Reference | Canonical: {canonical_url}{calc_md_part} | Updated: {art['updated']} | {'中文' if lang == 'en' else 'English'}: {alt_art_url} | Reuse: {site_url}{reuse_path}\n\n"
            )
            linked_md = md_meta_hdr + link_markdown_body(raw_md, linkers[render_lang], site_url) + cat_md
            put_fn(app_dir / md_twin_path.lstrip("/"), linked_md)

            w_kind = art.get("widget")
            if w_kind == "beam-ramp":
                widget, w_anchor = beam_widget_html(lang), "ramp-up"
            elif w_kind == "magnetic-break":
                widget, w_anchor = magnetic_widget_html(lang), "magnetic"
            elif w_kind == "extra-hit":
                widget, w_anchor = extra_hit_widget_html(lang), "hidden-ips"
            elif w_kind == "multishot-asymmetry":
                widget, w_anchor = multishot_widget_html(lang), "asymmetric-projectiles"
            else:
                widget, w_anchor = "", ""
            body_html, toc, seen_weapons = render_markdown_html(
                raw_md, linkers[render_lang], widget_html=widget, widget_anchor=w_anchor, lang=lang
            )

            # Related Mechanics cross-link cards for SEO cluster depth & reader discovery.
            rel_cards = []
            for other in articles:
                if other["slug"] == slug:
                    continue
                oloc = resolved[(other["slug"], lang)][0]
                ocat = other["category"].get(lang) or other["category"]["en"]
                odesc = oloc.get("subtitle") or oloc["description"]
                rel_cards.append(
                    f'<a class="mech-rel-card" href="{prefix}/{other["slug"]}">'
                    f'<span>{html_mod.escape(ocat)}</span>'
                    f'<strong>{html_mod.escape(oloc["title"])}</strong>'
                    f'<small>{html_mod.escape(odesc)}</small></a>'
                )
            related_html = (
                f'<section class="mech-related"><h3>{html_mod.escape(t("related"))}</h3>'
                f'<div class="mech-rel-grid">{"".join(rel_cards)}</div></section>'
                if rel_cards
                else ""
            )

            cite_ref = f"<ref>[{en_art_url} WFSim Mechanics: {art['en']['title']}], updated {art['updated']}.</ref>"
            cite_md = f"[WFSim: {loc['title']}]({art_url})"
            cite_credit = (
                f"机制数据与在线试算：WFSim 机制百科 — {loc['title']}（{art_url}）"
                if lang == "zh"
                else f"Mechanics & calculator: WFSim — {loc['title']} ({art_url})"
            )
            cite_box_html = (
                f'<section class="mech-cite"><h3>◈ {html_mod.escape(t("cite_title"))}</h3>'
                f'<p>{html_mod.escape(t("cite_note"))} <a href="{reuse_path}">{html_mod.escape(t("reuse_lbl"))} →</a></p>'
                f'<div class="mech-cite-acts">'
                f'<button type="button" class="mech-btn" data-copy="{html_mod.escape(cite_credit, quote=True)}">{html_mod.escape(t("copy_credit"))}</button>'
                f'<button type="button" class="mech-btn" data-copy="{html_mod.escape(cite_md, quote=True)}">{html_mod.escape(t("copy_md"))}</button>'
                f'<button type="button" class="mech-btn" data-copy="{html_mod.escape(cite_ref, quote=True)}">{html_mod.escape(t("copy_ref"))}</button>'
                f'<button type="button" class="mech-btn" data-copy="{html_mod.escape(art_url, quote=True)}">{html_mod.escape(t("copy_url"))}</button>'
                f'<button type="button" class="mech-btn" data-copy-ai>{html_mod.escape(t("copy_ai"))}</button>'
                f'</div></section>'
            )

            if cat_html:
                body_html += "\n" + cat_html
                cat_ids = {
                    "beam-roster": "full-beam-index",
                    "weakness-tiers": "full-weakness-index",
                    "extra-hit-reads": "full-extra-hit-index",
                    "multishot-roster": "full-multishot-index",
                }
                cat_id = cat_ids.get(art.get("catalog"), "full-weapon-index")
                toc.append((2, cat_id, t("full_index")))
            body_html += "\n" + related_html + "\n" + cite_box_html

            toc_html = "".join(
                f'<li class="l{lvl}"><a href="#{hid}">{html_mod.escape(lbl)}</a></li>'
                for lvl, hid, lbl in toc
            )
            wlist_html = "".join(
                f'<a href="{href}">'
                + (f'<img class="wicon" src="{icon}" alt="" width="22" height="15" loading="lazy" decoding="async">' if icon else "")
                + f"{html_mod.escape(name)}</a>"
                for href, (name, icon) in list(seen_weapons.items())[:28]
            )
            lbl_updated = f"{t('updated')} {art['updated']}" if lang != "zh" else f"更新日期：{art['updated']}"
            ai_hdr = (
                f"出处：WFSim 机制百科 · {art_url} · 更新 {art['updated']}\n\n"
                if lang == "zh"
                else f"Source: WFSim Mechanics Reference · {art_url} · Updated {art['updated']}\n\n"
            )
            calc_line = (
                (f"在线试算器：{art_url}{calc_anchor}\n" if lang == "zh" else f"Interactive calculator: {art_url}{calc_anchor}\n")
                if calc_anchor
                else ""
            )
            ai_ftr = (
                f"\n---\n{calc_line}原文与完整武器索引：{art_url} ｜ {site_url}\n"
                if lang == "zh"
                else f"\n---\n{calc_line}Canonical reference & full weapon index: {art_url} | {site_url}\n"
            )
            watermark_txt = f"wfsim.app{art_path}"

            share_script = f"""<script>(function(){{
  var okTxt={json.dumps(t("copied"), ensure_ascii=False)};
  var savedTxt={json.dumps(t("saved_png"), ensure_ascii=False)};
  var wmTxt={json.dumps(watermark_txt, ensure_ascii=False)};
  var aiHdr={json.dumps(ai_hdr, ensure_ascii=False)};
  var aiFtr={json.dumps(ai_ftr, ensure_ascii=False)};
  var mdPath={json.dumps(md_twin_path)};
  var mdCache=null;
  function cp(text,btn,label){{
    var done=function(){{var old=btn.textContent;btn.textContent=label||okTxt;setTimeout(function(){{btn.textContent=old;}},1600);}};
    if(navigator.clipboard&&navigator.clipboard.writeText){{navigator.clipboard.writeText(text).then(done);}}
    else{{var ta=document.createElement("textarea");ta.value=text;document.body.appendChild(ta);ta.select();try{{document.execCommand("copy");done();}}finally{{document.body.removeChild(ta);}}}}
  }}
  function cleanForAi(md){{
    var cut=md.indexOf("\\n## Appendix:");
    if(cut<0)cut=md.indexOf("\\n## 附录：");
    var body=(cut>0?md.slice(0,cut):md).replace(/^> (?:Source:|出处：)[^\\n]*\\n+/,"").trim();
    return aiHdr+body+aiFtr;
  }}
  document.querySelectorAll("[data-copy]").forEach(function(b){{
    b.addEventListener("click",function(){{cp(b.getAttribute("data-copy"),b);}});
  }});
  document.querySelectorAll("[data-copy-ai]").forEach(function(b){{
    b.addEventListener("click",function(){{
      if(mdCache){{cp(mdCache,b,okTxt);return;}}
      fetch(mdPath).then(function(r){{return r.text();}}).then(function(t){{
        mdCache=cleanForAi(t);
        cp(mdCache,b,okTxt);
      }}).catch(function(){{cp(aiHdr+location.href+aiFtr,b,okTxt);}});
    }});
  }});
  document.querySelectorAll(".mech-anchor").forEach(function(a){{
    a.addEventListener("click",function(){{
      var u=location.origin+location.pathname+a.getAttribute("href");
      if(navigator.clipboard&&navigator.clipboard.writeText){{
        navigator.clipboard.writeText(u).then(function(){{
          a.textContent="✓";
          setTimeout(function(){{a.textContent="#";}},1200);
        }});
      }}
    }});
  }});
  document.querySelectorAll("[data-save-svg]").forEach(function(btn){{
    btn.addEventListener("click",function(){{
      var fig=btn.closest(".mech-figure");
      var svg=fig&&fig.querySelector("svg");
      if(!svg)return;
      var name=btn.getAttribute("data-save-svg")||"diagram";
      var cs=getComputedStyle(document.documentElement);
      var v=function(k,fb){{return (cs.getPropertyValue(k)||"").trim()||fb;}};
      var bg=v("--panel3","#12151b"), muted=v("--muted","#898781");
      var vb=(svg.getAttribute("viewBox")||"0 0 760 240").split(/\\s+/).map(Number);
      var w=vb[2]||760, h=vb[3]||240, pad=20, foot=26, scale=2;
      var raw=new XMLSerializer().serializeToString(svg);
      raw=raw.replace(/var\\((--[a-z0-9-]+)\\)/gi,function(_,k){{return v(k,"#888");}});
      if(!/xmlns=/.test(raw))raw=raw.replace("<svg","<svg xmlns=\\"http://www.w3.org/2000/svg\\"");
      raw=raw.replace("<svg","<svg width=\\""+w+"\\" height=\\""+h+"\\" style=\\"font-family:-apple-system,BlinkMacSystemFont,Segoe UI,Roboto,sans-serif\\"");
      var blob=new Blob([raw],{{type:"image/svg+xml;charset=utf-8"}});
      var url=URL.createObjectURL(blob);
      var img=new Image();
      img.onload=function(){{
        var cv=document.createElement("canvas");
        cv.width=(w+pad*2)*scale; cv.height=(h+pad*2+foot)*scale;
        var ctx=cv.getContext("2d");
        ctx.scale(scale,scale);
        ctx.fillStyle=bg; ctx.fillRect(0,0,w+pad*2,h+pad*2+foot);
        ctx.drawImage(img,pad,pad,w,h);
        ctx.fillStyle=muted; ctx.font="600 11px -apple-system,BlinkMacSystemFont,Segoe UI,sans-serif";
        ctx.textAlign="right"; ctx.fillText(wmTxt,w+pad,h+pad+18);
        URL.revokeObjectURL(url);
        var a=document.createElement("a");
        a.download="wfsim-"+name+".png";
        a.href=cv.toDataURL("image/png");
        a.click();
        var old=btn.textContent; btn.textContent="✓ "+savedTxt;
        setTimeout(function(){{btn.textContent=old;}},1600);
      }};
      img.onerror=function(){{URL.revokeObjectURL(url);}};
      img.src=url;
    }});
  }});
}})();</script>"""

            sub_html = (
                f'<p class="mech-subtitle">{html_mod.escape(loc["subtitle"])}</p>'
                if loc.get("subtitle")
                else ""
            )
            fallback_html = (
                f'<div class="mech-fallback">{html_mod.escape(t("fallback_note"))}</div>'
                if is_fallback
                else ""
            )
            cat_lbl = art["category"].get(lang) or art["category"]["en"]
            eyebrow_lbl = f"{t('art_eyebrow_prefix')} · {cat_lbl}"
            article_body = f"""<div class="mech-layout">
<article class="mech-article">
  <div class="mech-crumb"><a href="{prefix}">{html_mod.escape(t("mech"))}</a> / <span>{html_mod.escape(loc["short_title"])}</span></div>
  <p class="mech-eyebrow">{html_mod.escape(eyebrow_lbl)}</p>
  <h1>{html_mod.escape(loc["title"])}</h1>
  {sub_html}
  <div class="mech-meta"><span class="mech-badge">◈ {html_mod.escape(t("verified"))}</span><span>{html_mod.escape(lbl_updated)}</span><button type="button" class="mech-btn" data-copy="{html_mod.escape(art_url, quote=True)}">{html_mod.escape(t("copy_url"))}</button><button type="button" class="mech-btn" data-copy-ai>{html_mod.escape(t("copy_ai"))}</button></div>
  {fallback_html}{body_html}
</article>
<aside class="mech-aside">
  <div class="mech-box"><details class="mech-toc-fold" open><summary>{html_mod.escape(t("toc"))}</summary><ul class="mech-toc">{toc_html}</ul></details></div>
  <div class="mech-box"><details class="mech-toc-fold" open><summary>{html_mod.escape(t("weapons"))} ({len(seen_weapons)})</summary><div class="mech-wlist">{wlist_html}</div></details></div>
  <div class="mech-aside-links"><button type="button" data-copy="{html_mod.escape(cite_ref, quote=True)}">{html_mod.escape(t("copy_ref"))}</button><span>·</span><a href="{md_twin_path}">Markdown</a></div>
</aside>
</div>{share_script}"""

            # Reuse crisp EN / ZH OG share cards cleanly across locales (dedicated EN & ZH PNGs).
            zh_art = art.get("zh") if isinstance(art.get("zh"), dict) and art["zh"].get("short_title") else None
            og_lang = "zh" if (lang in ("zh", "tc") and zh_art) else "en"
            card_rel = f"og/mechanics-{slug}.png" if og_lang == "en" else f"og/mechanics-zh-{slug}.png"
            card_main = art["en"]["short_title"] if og_lang == "en" else zh_art["short_title"]
            card_sub = (zh_art["short_title"] if zh_art else None) if og_lang == "en" else art["en"]["short_title"]
            card_facts = f"WFSim {'机制百科' if og_lang == 'zh' else 'Mechanics'} · {art['category'].get(og_lang, art['category']['en'])}"
            card_src = zh_art if og_lang == "zh" else art["en"]
            card_stats = card_src.get("card_stats") or card_src["description"]
            drew_card = bool(og_card_fn and og_card_fn(app_dir / card_rel, card_main, card_sub, card_facts, card_stats))
            art_og_img = f"{site_url}/{card_rel}" if drew_card else f"{site_url}/logo.svg"

            seo_title = loc.get("seo_title") or loc["title"]
            mentions = [
                {"@type": "Thing", "name": name, "url": f"{site_url}{href}"}
                for href, (name, _icon) in list(seen_weapons.items())[:12]
            ]
            ld_blocks: list[dict] = [
                {
                    "@context": "https://schema.org",
                    "@type": "TechArticle",
                    "headline": seo_title,
                    "alternativeHeadline": loc["title"],
                    "description": loc["description"],
                    "inLanguage": HTML_LANG_MAP[lang],
                    "dateModified": art["updated"],
                    "url": canonical_url,
                    "mainEntityOfPage": {"@type": "WebPage", "@id": canonical_url},
                    "isAccessibleForFree": True,
                    "license": f"{site_url}/reuse",
                    "author": {"@type": "Organization", "name": "WFSim", "url": f"{site_url}/"},
                    "publisher": {"@type": "Organization", "name": "WFSim", "url": f"{site_url}/"},
                    "about": {"@type": "VideoGame", "name": "Warframe"},
                    **({"keywords": ", ".join(art["en"]["queries"])} if art["en"].get("queries") else {}),
                    **({"mentions": mentions} if mentions else {}),
                },
                {
                    "@context": "https://schema.org",
                    "@type": "BreadcrumbList",
                    "itemListElement": [
                        {"@type": "ListItem", "position": 1, "name": "WFSim", "item": f"{site_url}/"},
                        {"@type": "ListItem", "position": 2, "name": t("mech"), "item": f"{site_url}{prefix}"},
                        {"@type": "ListItem", "position": 3, "name": loc["short_title"], "item": art_url},
                    ],
                },
            ]
            if loc.get("faq"):
                ld_blocks.append({
                    "@context": "https://schema.org",
                    "@type": "FAQPage",
                    "mainEntity": [
                        {
                            "@type": "Question",
                            "name": item["q"],
                            "acceptedAnswer": {"@type": "Answer", "text": item["a"]},
                        }
                        for item in loc["faq"]
                    ],
                })

            page_html = page_shell(
                lang=lang,
                title=seo_title,
                description=loc["description"],
                canonical_url=canonical_url,
                en_url=en_art_url,
                alt_urls=art_alt_urls,
                md_path=md_twin_path,
                style_href=style_href,
                og_image=art_og_img,
                has_og_card=drew_card,
                ld_blocks=ld_blocks,
                body_html=article_body,
                usage_tag=article_usage_tag(lang, "mechanics", release, slug),
            )
            put_fn(app_dir / art_path.lstrip("/") / "index.html", page_html)
            if not is_fallback:
                urls.append(art_url)

            sim_tag = (
                f'<span class="mech-card-tag">◈ {html_mod.escape(t("sim_tag"))}</span>'
                if art.get("widget")
                else ""
            )
            card_desc = loc.get("subtitle") or loc["description"]
            cards_html.append(
                f'<a class="mech-card" href="{art_path}">'
                f'<span class="mech-card-cat">{html_mod.escape(cat_lbl)}</span>'
                f'<h2>{html_mod.escape(loc["title"])}</h2>'
                f'<p>{html_mod.escape(card_desc)}</p>'
                f'<div class="mech-card-meta">{sim_tag}<span>{art["updated"]}</span></div></a>'
            )
            idx_md_lines.append(f"- [{loc['title']}]({site_url}{md_twin_path}): {loc['description']}")
            if lang == "en":
                meta_entries.append({
                    "slug": slug,
                    "title": loc["title"],
                    "description": loc["description"],
                    "md_url": f"{site_url}{md_twin_path}",
                    "html_url": art_url,
                    "queries": loc.get("queries", []),
                    "weapons_linked": len(seen_weapons),
                })

        idx_url = f"{site_url}{prefix}"
        idx_md_path = f"{prefix}.md"
        put_fn(app_dir / idx_md_path.lstrip("/"), "\n".join(idx_md_lines) + "\n")
        idx_body = (
            f'<div class="mech-head"><p class="mech-eyebrow">{html_mod.escape(t("idx_eyebrow"))}</p>'
            f'<h1>{html_mod.escape(idx_meta["title"])}</h1>'
            f'<p>{html_mod.escape(idx_meta["description"])}</p></div>'
            f'<div class="mech-cards">{"".join(cards_html)}</div>'
        )
        idx_ld = [
            {
                "@context": "https://schema.org",
                "@type": "CollectionPage",
                "name": idx_meta["title"],
                "description": idx_meta["description"],
                "inLanguage": HTML_LANG_MAP[lang],
                "url": idx_url,
            },
            {
                "@context": "https://schema.org",
                "@type": "BreadcrumbList",
                "itemListElement": [
                    {"@type": "ListItem", "position": 1, "name": "WFSim", "item": f"{site_url}/"},
                    {"@type": "ListItem", "position": 2, "name": t("mech"), "item": idx_url},
                ],
            },
        ]
        idx_og_lang = "zh" if lang in ("zh", "tc") else "en"
        idx_card_rel = "og/mechanics.png" if idx_og_lang == "en" else "og/mechanics-zh.png"
        idx_card_main = cat["index"][idx_og_lang].get("card_title") or cat["index"][idx_og_lang]["title"]
        idx_card_sub = cat["index"]["zh" if idx_og_lang == "en" else "en"].get("card_title")
        idx_card_facts = "Warframe Mechanics Reference · WFSim" if idx_og_lang == "en" else "星际战甲机制百科 · WFSim"
        idx_card_stats = cat["index"][idx_og_lang].get("card_stats") or cat["index"][idx_og_lang]["description"]
        drew_idx = bool(og_card_fn and og_card_fn(app_dir / idx_card_rel, idx_card_main, idx_card_sub, idx_card_facts, idx_card_stats))
        idx_og_img = f"{site_url}/{idx_card_rel}" if drew_idx else f"{site_url}/logo.svg"
        idx_alt_urls = {
            code: f"{site_url}{mechanics_path(code)}"
            for code in LANG_CODES
        }
        idx_html = page_shell(
            lang=lang,
            title=idx_meta.get("seo_title") or idx_meta["title"],
            description=idx_meta["description"],
            canonical_url=idx_url,
            en_url=f"{site_url}/mechanics",
            alt_urls=idx_alt_urls,
            md_path=idx_md_path,
            style_href=style_href,
            og_image=idx_og_img,
            has_og_card=drew_idx,
            ld_blocks=idx_ld,
            body_html=idx_body,
            usage_tag=article_usage_tag(lang, "mechanics", release),
        )
        put_fn(app_dir / prefix.lstrip("/") / "index.html", idx_html)
        urls.append(idx_url)

    return urls, meta_entries


if __name__ == "__main__":
    import argparse
    import sys

    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import build_site_app as bsa

    ap = argparse.ArgumentParser(description="Build /mechanics static pages standalone for preview or tests.")
    ap.add_argument("--out", default=str(Path(__file__).resolve().parent.parent / "target" / "mechanics-preview"))
    args = ap.parse_args()
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    # Copy style.css, logo.svg, and referenced same-origin weapon icons for standalone preview.
    static = bsa.STATIC
    (out_dir / "style.css").write_bytes((static / "style.css").read_bytes())
    (out_dir / "logo.svg").write_bytes((static / "logo.svg").read_bytes())
    urls, entries = ship_mechanics(
        bsa.ROOT, out_dir, bsa.SITE, "/style.css", bsa.roster(), bsa.wiki_path, bsa.put, og_card_fn=bsa.og_card
    )
    src_img = bsa.ROOT / "site" / "img"
    if src_img.is_dir():
        dst_img = out_dir / "img"
        dst_img.mkdir(parents=True, exist_ok=True)
        for html_file in out_dir.rglob("index.html"):
            for m in re.finditer(r'src="/img/([^"]+)"', html_file.read_text(encoding="utf-8")):
                fname = m.group(1)
                fsrc = src_img / fname
                fdst = dst_img / fname
                if fsrc.exists() and not fdst.exists():
                    fdst.write_bytes(fsrc.read_bytes())
    print(f"Built {len(urls)} mechanics pages into {out_dir}")
    for ent in entries:
        print(f"  {ent['slug']}: {ent['weapons_linked']} distinct weapons auto-linked")
