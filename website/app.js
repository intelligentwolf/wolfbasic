(function () {
  "use strict";

  const RELEASE_BASE = "https://github.com/intelligentwolf/wolfbasic/releases/latest/download";
  const DEFAULT_VERSION = "v0.4.0";

  // 1. Theme Toggle (Forge Dark / Forge Light)
  const themeBtn = document.getElementById("theme-toggle");
  function syncThemeButton() {
    if (!themeBtn) return;
    const isLight = document.documentElement.dataset.theme === "light";
    themeBtn.textContent = isLight ? "Dark Mode" : "Light Mode";
    themeBtn.setAttribute("aria-pressed", String(isLight));
    themeBtn.setAttribute(
      "aria-label",
      isLight ? "Switch to Forge Dark theme" : "Switch to Forge Light theme"
    );
  }
  syncThemeButton();

  if (themeBtn) {
    themeBtn.addEventListener("click", function () {
      const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
      document.documentElement.dataset.theme = next;
      try {
        localStorage.setItem("wb-theme", next);
      } catch (_) {}
      syncThemeButton();
      announceStatus(next === "light" ? "Switched to Forge Light theme" : "Switched to Forge Dark theme");
    });
  }

  // 2. Mobile Navigation Drawer
  const navToggle = document.getElementById("nav-toggle");
  const mobileDrawer = document.getElementById("mobile-drawer");
  function setDrawerOpen(open) {
    if (!navToggle || !mobileDrawer) return;
    mobileDrawer.hidden = !open;
    navToggle.setAttribute("aria-expanded", String(open));
    navToggle.setAttribute("aria-label", open ? "Close navigation menu" : "Open navigation menu");
  }

  if (navToggle && mobileDrawer) {
    navToggle.addEventListener("click", function () {
      setDrawerOpen(mobileDrawer.hidden);
    });
    mobileDrawer.addEventListener("click", function (ev) {
      if (ev.target && ev.target.tagName === "A") {
        setDrawerOpen(false);
      }
    });
    document.addEventListener("keydown", function (ev) {
      if (ev.key === "Escape" && !mobileDrawer.hidden) {
        setDrawerOpen(false);
        navToggle.focus();
      }
    });
  }

  // 3. Accessible Toast Status Region
  const toastEl = document.getElementById("status-toast");
  let toastTimer = null;
  function announceStatus(msg, isError) {
    if (!toastEl) return;
    toastEl.textContent = msg;
    toastEl.style.borderLeftColor = isError ? "var(--danger)" : "var(--success)";
    toastEl.hidden = false;
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    if (!isError) {
      toastTimer = setTimeout(function () {
        toastEl.hidden = true;
      }, 3200);
    }
  }

  // 4. Accessible Tablists (click + arrow/home/end keyboard support)
  function activateTab(tablist, tabBtn) {
    const tabs = Array.from(tablist.querySelectorAll('[role="tab"]'));
    tabs.forEach(function (t) {
      const selected = t === tabBtn;
      t.setAttribute("aria-selected", String(selected));
      t.tabIndex = selected ? 0 : -1;
      const panelId = t.getAttribute("aria-controls");
      if (panelId) {
        const panel = document.getElementById(panelId);
        if (panel) {
          panel.hidden = !selected;
        }
      }
    });
    if (tablist.dataset.tablist === "ide-preview") {
      syncIdePreviewChrome(tabBtn.id);
    }
  }

  document.querySelectorAll('[role="tablist"]').forEach(function (tablist) {
    const tabs = Array.from(tablist.querySelectorAll('[role="tab"]'));
    tabs.forEach(function (tab, idx) {
      tab.addEventListener("click", function () {
        activateTab(tablist, tab);
      });
      tab.addEventListener("keydown", function (ev) {
        let nextIdx = null;
        if (ev.key === "ArrowRight") nextIdx = (idx + 1) % tabs.length;
        else if (ev.key === "ArrowLeft") nextIdx = (idx - 1 + tabs.length) % tabs.length;
        else if (ev.key === "Home") nextIdx = 0;
        else if (ev.key === "End") nextIdx = tabs.length - 1;
        if (nextIdx !== null) {
          ev.preventDefault();
          tabs[nextIdx].focus();
          activateTab(tablist, tabs[nextIdx]);
        }
      });
    });
  });

  // 5. OS Auto-Detection for Primary Download & Quick Start Tab
  function detectPlatform() {
    const ua = (navigator.userAgent || "").toLowerCase();
    const plat = (navigator.platform || "").toLowerCase();
    if (ua.includes("windows") || plat.includes("win")) {
      return {
        key: "windows",
        label: "Download for Windows",
        href: RELEASE_BASE + "/WolfBasic-0.4.0-windows-x86_64-Setup.exe",
        role: "windows-setup",
        external: true,
        qsTabId: "tab-qs-windows"
      };
    }
    if (ua.includes("mac os") || plat.includes("mac")) {
      return {
        key: "macos-arm",
        label: "Download for macOS",
        href: RELEASE_BASE + "/WolfBasic-0.4.0-macos-aarch64.dmg",
        role: "macos-arm-dmg",
        external: true,
        qsTabId: "tab-qs-macos"
      };
    }
    return {
      key: "linux",
      label: "Install on Linux",
      href: "#linux-repos",
      role: null,
      external: false,
      qsTabId: "tab-qs-linux"
    };
  }

  const detected = detectPlatform();
  const heroDlBtn = document.getElementById("hero-download-btn");
  let currentVersion = DEFAULT_VERSION;

  function updateHeroDownload(ver, overrideHref) {
    if (!heroDlBtn) return;
    heroDlBtn.href = overrideHref || detected.href;
    if (!detected.external) {
      heroDlBtn.removeAttribute("target");
      heroDlBtn.removeAttribute("rel");
    }
    heroDlBtn.innerHTML =
      detected.label + ' <span id="hero-version-text" class="tabular">' + ver + "</span>";
  }
  updateHeroDownload(currentVersion);

  const matchingCard = document.querySelector('[data-platform-card="' + detected.key + '"]');
  if (matchingCard) {
    matchingCard.classList.add("highlight");
  }
  const matchingQsTab = document.getElementById(detected.qsTabId);
  const qsTablist = document.querySelector('[data-tablist="quickstart-tabs"]');
  if (matchingQsTab && qsTablist) {
    activateTab(qsTablist, matchingQsTab);
  }

  // 6. Interactive Wolf Basic Studio Preview
  const ideProjectEl = document.getElementById("ide-window-project");
  const ideDockTitle = document.getElementById("ide-dock-title");
  const ideDockStatus = document.getElementById("ide-dock-status");
  const ideConsoleLog = document.getElementById("ide-console-log");
  const ideRunBtn = document.getElementById("ide-run-sim-btn");
  const ideClearBtn = document.getElementById("ide-clear-log-btn");
  const mockBtn = document.getElementById("mock-say-hello");
  const mockLbl = document.getElementById("mock-lbl-status");

  let activeIdeTab = "tab-ide-form";
  let clickCount = 0;
  let consoleTimerIds = [];

  function clearConsoleTimers() {
    consoleTimerIds.forEach(clearTimeout);
    consoleTimerIds = [];
  }

  function appendIdeLog(line) {
    if (!ideConsoleLog) return;
    const prefix = ideConsoleLog.textContent && ideConsoleLog.textContent.trim().length > 0 ? "\n" : "";
    ideConsoleLog.textContent += prefix + line;
    ideConsoleLog.scrollTop = ideConsoleLog.scrollHeight;
  }

  function syncIdePreviewChrome(tabId) {
    activeIdeTab = tabId;
    clearConsoleTimers();
    if (!ideProjectEl || !ideDockTitle || !ideRunBtn || !ideDockStatus) return;

    if (tabId === "tab-ide-form") {
      ideProjectEl.textContent = "WolfApp1.vbp";
      ideDockTitle.textContent = "Immediate Window";
      ideDockStatus.textContent = "Ready";
      ideDockStatus.style.color = "var(--success)";
      ideRunBtn.textContent = "Simulate Click";
    } else if (tabId === "tab-ide-code") {
      ideProjectEl.textContent = "DataDemo.vbp";
      ideDockTitle.textContent = "Immediate Window";
      ideDockStatus.textContent = "Ready";
      ideDockStatus.style.color = "var(--success)";
      ideRunBtn.textContent = "Eval ? RecordCount";
    } else {
      ideProjectEl.textContent = "HeartbeatService.vbp [Console]";
      ideDockTitle.textContent = "Console (No Windows)";
      ideDockStatus.textContent = "Idle";
      ideDockStatus.style.color = "var(--text-secondary)";
      ideRunBtn.textContent = "Run (F5)";
    }
  }
  syncIdePreviewChrome("tab-ide-form");

  function triggerFormHello() {
    clickCount += 1;
    if (mockLbl) {
      mockLbl.textContent = 'lblStatus.Caption = "Hello from Wolf Basic! (#' + clickCount + ')"';
    }
    appendIdeLog("Button clicked! (#" + clickCount + ")");
  }

  if (mockBtn) {
    mockBtn.addEventListener("click", triggerFormHello);
  }

  if (ideClearBtn && ideConsoleLog) {
    ideClearBtn.addEventListener("click", function () {
      clearConsoleTimers();
      ideConsoleLog.textContent = "";
      if (ideDockStatus) {
        ideDockStatus.textContent = "Cleared";
        ideDockStatus.style.color = "var(--text-secondary)";
      }
    });
  }

  if (ideRunBtn && ideConsoleLog) {
    ideRunBtn.addEventListener("click", function () {
      if (activeIdeTab === "tab-ide-form") {
        triggerFormHello();
      } else if (activeIdeTab === "tab-ide-code") {
        appendIdeLog("> ? datContacts.Recordset.RecordCount");
        appendIdeLog("3");
      } else {
        clearConsoleTimers();
        ideConsoleLog.textContent =
          "--- Running HeartbeatService (Console Mode, 0 visible windows) ---\n" +
          "Starting Wolf Basic Console Heartbeat Service (WolfMon)\n" +
          "Config: interval=500ms, ticks=3";
        if (ideDockStatus) {
          ideDockStatus.textContent = "Running Timer Loop";
          ideDockStatus.style.color = "var(--success)";
        }
        const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        const stepMs = reduced ? 10 : 420;
        [1, 2, 3].forEach(function (tick) {
          const tid = setTimeout(function () {
            const now = new Date().toTimeString().slice(0, 8);
            appendIdeLog("[" + now + "] Heartbeat #" + tick + " for WolfMon (SQLite rows=" + tick + ")");
            if (tick === 3) {
              appendIdeLog("Completed 3 ticks. SQLite heartbeat count=3\n--- Exited with code 0 ---");
              if (ideDockStatus) {
                ideDockStatus.textContent = "Exited (0)";
                ideDockStatus.style.color = "var(--steel-text)";
              }
            }
          }, tick * stepMs);
          consoleTimerIds.push(tid);
        });
      }
    });
  }

  // 7. Copy to Clipboard Buttons
  document.querySelectorAll("[data-copy-target]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const targetId = btn.getAttribute("data-copy-target");
      const target = targetId ? document.getElementById(targetId) : null;
      if (!target) return;
      const text = (target.innerText || target.textContent || "").trim();
      if (!navigator.clipboard || !navigator.clipboard.writeText) {
        announceStatus("Select and copy the snippet manually (clipboard API unavailable)", true);
        return;
      }
      navigator.clipboard.writeText(text).then(
        function () {
          const orig = btn.textContent;
          btn.textContent = "Copied";
          announceStatus("Copied snippet to clipboard");
          setTimeout(function () {
            btn.textContent = orig;
          }, 1800);
        },
        function () {
          announceStatus("Could not copy automatically — please copy manually", true);
        }
      );
    });
  });

  // 8. Non-blocking GitHub Latest Release Tag & Asset Check
  function formatMb(bytes) {
    return (bytes / 1000000).toFixed(1) + " MB";
  }

  function matchAssetRole(name) {
    if (name.endsWith("windows-x86_64-Setup.exe")) return { role: "windows-setup", short: null };
    if (name.endsWith("windows-x86_64.zip")) return { role: "windows-zip", short: "Portable .zip" };
    if (name.endsWith("macos-aarch64.dmg")) return { role: "macos-arm-dmg", short: null };
    if (name.endsWith("macos-aarch64.tar.gz")) return { role: "macos-arm-tgz", short: ".tar.gz" };
    if (name.endsWith("macos-x86_64.dmg")) return { role: "macos-x64-dmg", short: null };
    if (name.endsWith("macos-x86_64.tar.gz")) return { role: "macos-x64-tgz", short: ".tar.gz" };
    if (name.endsWith("_amd64.deb")) return { role: "linux-deb", short: ".deb" };
    if (name.endsWith(".x86_64.rpm")) return { role: "linux-rpm", short: ".rpm" };
    if (name.endsWith(".pkg.tar.zst")) return { role: "linux-arch", short: "Arch" };
    if (name.endsWith("linux-x86_64.tar.gz")) return { role: "linux-tgz", short: ".tar.gz" };
    return null;
  }

  if (typeof fetch === "function") {
    fetch("https://api.github.com/repos/intelligentwolf/wolfbasic/releases/latest", {
      headers: { Accept: "application/vnd.github+json" }
    })
      .then(function (r) {
        return r.ok ? r.json() : null;
      })
      .then(function (data) {
        if (!data || typeof data.tag_name !== "string" || !/^v\d+\.\d+\.\d+/.test(data.tag_name)) {
          return;
        }
        currentVersion = data.tag_name;
        const hBadge = document.getElementById("header-version-badge");
        const dlPill = document.getElementById("dl-version-pill");
        if (hBadge) hBadge.textContent = currentVersion;
        if (dlPill) dlPill.textContent = currentVersion;

        let heroHref = null;
        if (Array.isArray(data.assets)) {
          data.assets.forEach(function (asset) {
            if (!asset || !asset.name || !asset.browser_download_url) return;
            const info = matchAssetRole(asset.name);
            if (!info) return;
            const mb = typeof asset.size === "number" ? formatMb(asset.size) : "";
            const linkEl = document.querySelector('[data-asset-role="' + info.role + '"]');
            if (linkEl) {
              linkEl.href = asset.browser_download_url;
              if (info.short && mb) {
                linkEl.textContent = info.short + " (" + mb + ")";
              }
            }
            const sizeEl = document.querySelector('[data-size-role="' + info.role + '"]');
            if (sizeEl && mb) {
              sizeEl.innerHTML = asset.name + " &bull; " + mb;
            }
            if (detected.role && info.role === detected.role) {
              heroHref = asset.browser_download_url;
            }
          });
        }
        updateHeroDownload(currentVersion, heroHref);
      })
      .catch(function () {});
  }
})();
