const TABS = {
  setup: `$ eph setup
┌  ephtokens (eph) — Interactive Setup
│
◆  Choose proxy operating mode
│  ● Loopback URL Proxy (Recommended)
│    Zero CA required — injects *_BASE_URL + eph_ tokens
│  ○ Transparent HTTPS Proxy (Local CA)
│
◆  Select built-in presets to configure
│  ◼ github      https://api.github.com
│  ◻ openai      https://api.openai.com
│  ◼ anthropic   https://api.anthropic.com
│
◇  Configured 'github' -> https://api.github.com [OS Keychain]
◇  Configured 'anthropic' -> https://api.anthropic.com [OS Keychain]
└  Setup complete!`,

  run: `$ eph run --grant github:GET:/repos/* --ttl 15m --max-requests 50 -- \\
    sh -c 'curl -s -H "Authorization: Bearer $GITHUB_TOKEN" "$GITHUB_API_URL/repos/octocat/Hello-World"'

# Child process sees ONLY:
#   GITHUB_TOKEN=eph_8x9kQ2...
#   GITHUB_API_URL=http://127.0.0.1:54192/p/github

{
  "id": 1296269,
  "full_name": "octocat/Hello-World"
}

# Child exited -> tok_8f3a1c2b automatically revoked.`,

  https: `$ eph run --mode https-proxy --grant github:GET:/repos/* -- gh api /user

# Proxy binds 127.0.0.1 and injects:
#   HTTPS_PROXY=http://127.0.0.1:54210
#   SSL_CERT_FILE=~/.config/ephtokens/ca/ca-cert.pem
#   GITHUB_TOKEN=eph_3mP9zL...

HTTP/1.1 403 Forbidden
{
  "error": "DENY_SCOPE",
  "message": "request 'GET /user' is outside token scope"
}`
};

const SIM_CASES = {
  "GET /repos/octocat/Hello-World": {
    status: "200 OK",
    decision: "ALLOW",
    ok: true,
    normalized: "/repos/octocat/Hello-World",
    detail: "Matched GET:/repos/*. Swapped eph_... for OS Keychain secret and forwarded to https://api.github.com/repos/octocat/Hello-World.",
    audit: "2026-12-15 14:30:01  ALLOW       github  GET     /repos/octocat/Hello-World  200  tok_8f3a1c2b  42ms"
  },
  "DELETE /repos/octocat/Hello-World": {
    status: "403 Forbidden",
    decision: "DENY_SCOPE",
    ok: false,
    normalized: "/repos/octocat/Hello-World",
    detail: "Method DELETE is not permitted by token scope (allowed: GET:/repos/*, GET:/user). Upstream never contacted.",
    audit: "2026-12-15 14:30:04  DENY_SCOPE  github  DELETE  /repos/octocat/Hello-World  -    tok_8f3a1c2b  0ms"
  },
  "GET /repos/a/../../orgs/secret": {
    status: "403 Forbidden",
    decision: "DENY_SCOPE",
    ok: false,
    normalized: "/orgs/secret",
    detail: "Path normalized from /repos/a/../../orgs/secret -> /orgs/secret before scope check. Traversal blocked; upstream never contacted.",
    audit: "2026-12-15 14:30:08  DENY_SCOPE  github  GET     /orgs/secret                -    tok_8f3a1c2b  0ms"
  },
  "POST /user/keys": {
    status: "403 Forbidden",
    decision: "DENY_SCOPE",
    ok: false,
    normalized: "/user/keys",
    detail: "Request POST /user/keys is outside token scope. Upstream never contacted.",
    audit: "2026-12-15 14:30:11  DENY_SCOPE  github  POST    /user/keys                  -    tok_8f3a1c2b  0ms"
  }
};

const termOutput = document.getElementById("term-output");
const tabButtons = document.querySelectorAll(".term-tab");

function setTab(key) {
  termOutput.textContent = TABS[key];
  tabButtons.forEach((btn) => {
    const active = btn.dataset.tab === key;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
}

tabButtons.forEach((btn) => {
  btn.addEventListener("click", () => setTab(btn.dataset.tab));
});
setTab("setup");

const simResult = document.getElementById("sim-result");
const simButtons = document.querySelectorAll(".sim-btn");

function renderSim(reqKey) {
  const item = SIM_CASES[reqKey];
  const color = item.ok ? "var(--mint)" : "var(--red)";
  simResult.innerHTML = `
    <div style="color:${color};font-weight:600;margin-bottom:0.5rem;">HTTP/1.1 ${item.status} · ${item.decision}</div>
    <div style="color:var(--muted);margin-bottom:0.4rem;">Normalized path: <span style="color:var(--text)">${item.normalized}</span></div>
    <div style="color:#d6dde6;margin-bottom:0.85rem;">${item.detail}</div>
    <div style="color:var(--muted);font-size:0.75rem;border-top:1px solid var(--border);padding-top:0.65rem;">
      <div>audit_logs:</div>
      <div style="color:${color};margin-top:0.2rem;">${item.audit}</div>
    </div>
  `;
}

simButtons.forEach((btn) => {
  btn.addEventListener("click", () => {
    simButtons.forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    renderSim(btn.dataset.req);
  });
});
renderSim("GET /repos/octocat/Hello-World");

const INSTALL_CMDS = {
  curl: "curl -fsSL https://ephtokens.dev/install.sh | sh",
  npm: "npm i -g ephtokens && eph setup",
  cargo: "cargo install ephtokens && eph setup"
};

const installText = document.getElementById("install-text");
const installCopy = document.getElementById("install-copy");
const installTabs = document.querySelectorAll(".install-tab");

installTabs.forEach((btn) => {
  btn.addEventListener("click", () => {
    const key = btn.dataset.install;
    installTabs.forEach((b) => {
      const active = b === btn;
      b.classList.toggle("active", active);
      b.setAttribute("aria-selected", String(active));
    });
    installText.textContent = INSTALL_CMDS[key];
    installCopy.dataset.copy = INSTALL_CMDS[key];
  });
});

document.querySelectorAll(".copy-btn").forEach((btn) => {
  btn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(btn.dataset.copy);
      const prev = btn.textContent;
      btn.textContent = "Copied!";
      setTimeout(() => {
        btn.textContent = prev;
      }, 1400);
    } catch {
      btn.textContent = "Select & Copy";
    }
  });
});
