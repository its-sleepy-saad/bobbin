// Quiet-mode rules: which parts of each site to hide in each mode.
// Kept in one place so a layout change on a site is a one-line fix.
// Modes: "focus" (a work task is active), "drift" (Bobbin sees drift), "lockdown" (watching task material).
// "always" applies whenever the extension is paired, in every mode.
export const RULES = {
  "youtube.com": {
    always: [
      // Sidebar suggestions next to a playing video. The playlist panel (#playlist) is a sibling and stays.
      "#secondary #related", "ytd-watch-next-secondary-results-renderer",
      "ytd-notification-topbar-button-renderer",
      ".ytp-endscreen-content", ".ytp-ce-element", ".ytp-autonav-endscreen-countdown-overlay",
      "ytd-reel-shelf-renderer", "ytd-rich-shelf-renderer[is-shorts]"
    ],
    focus: [
      "ytd-browse[page-subtype=home] #contents",
      "ytd-watch-next-secondary-results-renderer",
      "ytd-reel-shelf-renderer", "ytd-rich-section-renderer",
      "a[title=Shorts]", "ytd-guide-entry-renderer:has(a[title=Shorts])", "ytd-mini-guide-entry-renderer[aria-label=Shorts]",
      ".ytp-endscreen-content", ".ytp-ce-element"
    ],
    drift: ["@focus"],
    lockdown: ["@focus", "ytd-comments#comments", "#related", "ytd-merch-shelf-renderer", "#chat"]
  },
  "facebook.com": {
    focus: ["div[role=feed]", "a[href*='/reel']", "a[href*='/watch']", "div[aria-label='Stories']"],
    drift: ["@focus"],
    lockdown: ["@focus"]
  },
  "instagram.com": {
    focus: ["main article", "a[href='/explore/']", "a[href='/reels/']", "main > div > div:has(article)"],
    drift: ["@focus"],
    lockdown: ["@focus"]
  },
  "reddit.com": {
    focus: ["shreddit-feed", "#main-content > div > div:has(shreddit-post)", "[data-testid=frontpage-sidebar]"],
    drift: ["@focus"],
    lockdown: ["@focus"]
  },
  "x.com": {
    focus: ["[aria-label='Timeline: Your Home Timeline']", "[data-testid=sidebarColumn] section", "[aria-label='Timeline: Trending now']"],
    drift: ["@focus"],
    lockdown: ["@focus"]
  }
};
RULES["twitter.com"] = RULES["x.com"];

export function cssFor(host, mode, paired = true) {
  const site = Object.keys(RULES).find((h) => host === h || host.endsWith("." + h));
  if (!site || !paired) return "";
  const expand = (list) => list.flatMap((s) => (s.startsWith("@") ? expand(RULES[site][s.slice(1)] || []) : [s]));
  const sel = [...(RULES[site].always || []), ...(mode && mode !== "off" ? expand(RULES[site][mode] || []) : [])];
  return sel.length ? sel.join(",\n") + " { display: none !important; }" : "";
}
