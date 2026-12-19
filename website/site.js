// File names carry the version, so the download buttons are filled from the
// latest published RustClicker release. Without an answer from GitHub they keep
// their default link, the releases page.
const REPO = "LuLuneGMD/LuLune-Auto-Clicker";

function visitorSystem() {
  const agent = navigator.userAgent;
  if (/Android|iPhone|iPad/.test(agent)) return null;
  if (/Windows/.test(agent)) return "windows";
  if (/Macintosh/.test(agent)) return "mac";
  return /Linux|X11/.test(agent) ? "linux" : null;
}

const megabytes = (bytes) => `${Math.max(1, Math.round(bytes / 1e6))} MB`;

function showRelease(release, system) {
  const version = release.tag_name.replace(/^v/, "");
  for (const button of document.querySelectorAll("[data-file]")) {
    const asset = release.assets.find((a) => a.name.endsWith(button.dataset.file));
    if (!asset) continue;
    button.href = asset.browser_download_url;
    const size = document.createElement("small");
    size.textContent = megabytes(asset.size);
    button.append(" ", size);
  }
  const note = document.getElementById("release-note");
  const link = document.createElement("a");
  link.href = release.html_url;
  link.textContent = "What changed";
  note.replaceChildren(`Version ${version}. `, link);

  // Linux has three formats to choose from: the button keeps leading to them.
  const names = { windows: "Download for Windows", mac: "Download for macOS" };
  const file = document.querySelector(`[data-os="${system}"] .files .primary`);
  if (names[system] && file) {
    const main = document.getElementById("main-download");
    main.href = file.href;
    main.textContent = names[system];
  }
}

function showUnreleased() {
  document.body.classList.add("unreleased");
  for (const button of document.querySelectorAll("[data-file]")) {
    button.removeAttribute("href");
    button.setAttribute("aria-disabled", "true");
  }
  const note = document.getElementById("release-note");
  const link = document.createElement("a");
  link.href = "#previous";
  link.textContent = "LuLune AutoClicker 2.0.1";
  note.replaceChildren("The first version is not published yet. These buttons will work as soon as it is. Until then, you can use ", link, ".");
}

async function loadRelease(system) {
  try {
    const answer = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=30`);
    if (!answer.ok) return;
    const releases = await answer.json();
    const release = releases.find(
      (r) => !r.draft && !r.prerelease && r.assets.some((a) => a.name.startsWith("RustClicker")),
    );
    if (release) showRelease(release, system);
    else showUnreleased();
  } catch {
    // Offline or blocked: the default links still work.
  }
}

const system = visitorSystem();
for (const card of document.querySelectorAll(`[data-os="${system}"]`)) card.classList.add("yours");
loadRelease(system);

const discord = document.getElementById("copy-discord");
discord.addEventListener("click", async () => {
  const label = discord.textContent;
  try {
    await navigator.clipboard.writeText(discord.dataset.user);
    discord.textContent = "Copied";
  } catch {
    discord.textContent = discord.dataset.user;
  }
  discord.disabled = true;
  setTimeout(() => {
    discord.textContent = label;
    discord.disabled = false;
  }, 1800);
});
