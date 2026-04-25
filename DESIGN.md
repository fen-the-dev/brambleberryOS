# brambleberryOS
## High-Level Design Document
*An open, web-first Linux operating system. No proprietary SDKs. No platform tax. No gatekeepers.*

> **Vision Statement:** An operating system can be a platform without being a prison. Every layer of this stack is open, auditable, and replaceable by design — not as an afterthought.

---

*[ GRAPHIC: System Stack Diagram — see description in §1 ]*

---

## Contents

1. [Motivation & Philosophy](#1-motivation--philosophy)
2. [Architecture Overview](#2-architecture-overview)
3. [The Compositor Layer (Rust/Native)](#3-the-compositor-layer)
4. [The Web Shell Layer](#4-the-web-shell-layer)
5. [Application Model — PWAs](#5-application-model--progressive-web-apps)
6. [Extension Model — Web Components via URL](#6-extension-model--web-components-via-url)
7. [Capability-Based Permission System](#7-capability-based-permission-system)
8. [AI as a First-Class Citizen](#8-ai-as-a-first-class-citizen)
9. [Hardware Strategy](#9-hardware-strategy)
10. [Prior Art & Differentiation](#10-prior-art--differentiation)
11. [Milestones & Build Sequence](#11-milestones--build-sequence)
12. [Funding & Sustainability](#12-funding--sustainability)

---

## 1. Motivation & Philosophy

Modern mobile platforms are extractive by design. App stores take 15–30% of every transaction. Proprietary SDKs create lock-in. Permission systems are theater. AI features route your data through corporate clouds. The net effect is that the device you own is a platform somebody else controls.

This project is a bet that it doesn't have to be that way. Not as a utopian gesture, but as a concrete engineering claim: a useful, daily-driveable operating system can be built entirely from open standards — and that openness can be a structural property of the architecture, not a marketing promise.

### 1.1 Core Ethos

- **Unexploitable by design.** No single party — including the OS authors — can extract rent from users or developers. The architecture makes it structurally impossible, not just against policy.
- **Open by default.** Every layer of the stack is open source. Every extension format is a web standard. There is no proprietary API to learn, no SDK to download, no certification to obtain.
- **Personal productivity first.** Success is a working daily driver the author actually uses — not market share, not a startup exit. This keeps scope honest and motivation intrinsic.
- **Web platform as architecture, not compromise.** The web is chosen for its composability, openness, and longevity — not as a shortcut. Web components as extensions and PWAs as apps is a genuine architectural thesis.

### 1.2 The Mastodon Comparison

Mastodon didn't win the mainstream. It also didn't need to in order to matter. It proved a thesis, attracted aligned users, and demonstrated that a social platform can exist outside of advertising incentives. This project targets the same kind of success: a working, principled platform that a small community genuinely trusts. No advertisers want to monetize Mastodon. None will want to monetize this either — and that's the point.

---

## 2. Architecture Overview

The system is composed of four layers that interact through well-defined interfaces. From bottom to top:

| Layer | Description |
|-------|-------------|
| **Linux Kernel** | Mainline Linux. No custom patches required. Hardware abstraction, scheduling, device drivers. |
| **Rust Compositor** | Thin Wayland compositor. Manages display surfaces, input routing, and system hardware bridges (sensors, power, connectivity). Exposes capabilities to the web layer via IPC. |
| **Web Renderer Shell** | A web engine (WebKit/Servo/Chromium-derived) runs as the primary shell surface — not inside a window, but as the compositor's display layer. The shell UI is HTML, CSS, and JS. |
| **Web Components & PWAs** | All user-facing UI: launcher, status bar, widgets, notifications, settings. Extensions are standard web components. Apps are PWAs. Installed by URL, no gatekeeper. |

*[ GRAPHIC: Layer Cake Diagram — four bands labeled Kernel / Compositor / Web Shell / Components+PWAs, with arrows showing data flow and capability gates between layers ]*

The key design choice is that the web renderer is not an app running on the OS — it is the OS surface. The compositor owns the display; the web renderer is the compositor's sole content layer. This is analogous to how ChromeOS is built, but without the proprietary Chrome infrastructure.

---

## 3. The Compositor Layer

The Rust compositor is intentionally minimal. Its responsibilities are exactly three things: own the display, route input, and bridge hardware capabilities to the web layer. It does nothing else.

### 3.1 Responsibilities

- Wayland compositor: manages surfaces, handles input events, applies z-ordering
- Hardware bridges: power management, connectivity (Wi-Fi, BT), sensor access, audio routing
- Capability IPC: exposes a Unix domain socket that the web renderer queries for system capabilities
- AI inference routing: proxies inference requests to the local model daemon or LAN endpoints

### 3.2 Technology Choices

- **Language:** Rust. Memory safety without a GC is important at the compositor level. Wayland compositors have a history of security-sensitive bugs.
- **Wayland library:** Smithay (pure Rust Wayland compositor library) or wlroots bindings. Smithay is preferred for ideological consistency; wlroots for pragmatism if Smithay proves limiting.
- **IPC protocol:** Unix domain sockets with a simple JSON or Cap'n Proto message format. The web renderer calls into this to request capabilities.

### 3.3 What the Compositor Explicitly Does Not Do

- It does not render any UI. There are no GTK widgets, no native chrome, no system dialogs.
- It does not manage app lifecycles. The web shell handles that.
- It does not implement a permission UI. Permission prompts are web components.

This separation is intentional. Keeping the compositor dumb and the web layer rich makes the system easier to port, easier to test, and easier to reason about.

---

## 4. The Web Shell Layer

The shell is a collection of standard web components that run inside the web renderer and compose the visible interface of the OS. From the user's perspective, everything they see is a web page. From an engineering perspective, every UI element is an auditable, replaceable HTML/CSS/JS component.

### 4.1 Shell Components

| Component | Purpose |
|-----------|---------|
| `<system-launcher>` | App grid, search, recently used. The home screen. |
| `<status-bar>` | Time, battery, Wi-Fi, BT, notification count. |
| `<notification-center>` | Notification tray, grouped by app. |
| `<permission-prompt>` | Capability grant UI. Declarative, human-readable. |
| `<lock-screen>` | Auth surface. PIN, biometric (if hardware present). |
| `<settings-shell>` | System settings: connectivity, display, AI model registry, extension management. |
| `<quick-settings>` | Slide-down panel: toggles, brightness, volume. |

### 4.2 The Shell API Surface

The web renderer exposes a small set of JavaScript APIs that bridge to the compositor — analogous to how browsers expose `navigator.geolocation`. These APIs are only available to trusted shell components, not to arbitrary PWAs.

```js
navigator.system.battery         // battery level + charging state
navigator.system.connectivity    // Wi-Fi, BT on/off, network status
navigator.ai.complete(opts)       // inference routing (see §8)
navigator.capabilities.request()  // trigger a permission prompt
```

### 4.3 Theming

The shell uses CSS custom properties for theming. Any web component that respects the property contract is automatically themeable. A user can install a theme web component via URL, exactly like an extension — the OS does not have a proprietary theming SDK.

---

## 5. Application Model — Progressive Web Apps

Apps are PWAs. There is no other app format. This is not a limitation — it is the thesis. If a PWA can do it, the OS can do it. If it can't, that's a gap in the web platform worth contributing upstream to fill.

### 5.1 Why PWAs

- **Zero-friction distribution:** any URL is a potential app. No app store submission, no review, no 30% cut.
- **Open standards:** PWA APIs are W3C-specified. Apps written for this OS work in any browser.
- **Progressive enhancement:** apps degrade gracefully when capabilities aren't available.
- **Mature ecosystem:** PWA support in major web engines is production-quality in 2026.

### 5.2 What PWAs Get on This Platform

Because the web renderer is the shell surface, not a sandboxed browser tab, PWAs can be granted deeper capabilities than they'd receive in a conventional browser context — subject to user approval via the capability system.

| Capability | Notes |
|------------|-------|
| Persistent background execution | Service workers with fewer artificial constraints |
| Local AI inference | `navigator.ai` access, with capability grant |
| Cross-app context (read-only) | `ai:context:screen` with explicit user grant |
| Hardware access | Camera, microphone, sensors — capability-gated, never implicit |
| Full-screen display | With system chrome optionally hidden |
| Filesystem access (scoped) | Via capability grant, to user-approved directories only |

---

## 6. Extension Model — Web Components via URL

Extensions, widgets, and shell customizations are standard web components, installable by pointing the system at a URL. There is no extension store. There is no approval process. There is no SDK.

*[ GRAPHIC: URL-to-Extension Flow — arrow from URL input → fetch manifest → declare capabilities → user approves → component mounted in shell ]*

### 6.1 How It Works

Installing an extension is three steps. The user provides a URL. The OS fetches a manifest from that URL declaring the component's name, capabilities requested, and entry point. The user reviews the capability requests and approves or denies. The web component is mounted into the shell surface.

### 6.2 Example Extension Manifest

```json
{
  "name": "weather-widget",
  "display_name": "Current Weather",
  "entry": "./weather-widget.js",
  "capabilities": [
    "location:coarse",
    "network:fetch",
    "ai:inference:local"
  ],
  "slots": ["home-screen", "lock-screen"]
}
```

### 6.3 What Makes This Significant

- **The extension catalog is the open web.** Any developer who publishes a web component — to GitHub Pages, a personal server, anywhere — has published an extension.
- **AI-generated extensions are first-class.** Generating a web component is something current AI tools do well. "Make me a widget that shows my next calendar event as a train departure board" becomes a real user action.
- **Zero lock-in by architecture.** A web component that works here works in any browser that supports custom elements. The OS cannot trap developers.

---

## 7. Capability-Based Permission System

Permissions are declared, not requested at runtime. Every app and extension states the capabilities it needs in its manifest, before the user installs it. The permission prompt is shown once, at install time, in plain language. There are no pop-ups during use.

### 7.1 Capability Taxonomy

| Capability | Meaning |
|------------|---------|
| `location:precise` / `location:coarse` | GPS or approximate location |
| `network:fetch` | Outbound HTTP requests |
| `network:fetch:restricted` | Only to manifest-declared domains |
| `ai:inference:local` | On-device inference only — never leaves the device |
| `ai:inference:lan` | Local network inference endpoints |
| `ai:inference:remote` | User-configured remote endpoint |
| `ai:context:screen` | Read the current screen context (cross-app, requires explicit grant) |
| `ai:context:clipboard` | Read clipboard content |
| `storage:local` | Persistent local storage (scoped to component) |
| `camera` | Camera access |
| `microphone` | Microphone access |
| `notifications:push` | Send notifications |

### 7.2 Design Principles

- **Capabilities are additive.** An extension can only do what it declared. It cannot escalate.
- **Revocation is instant.** The user can withdraw any capability at any time from settings.
- **AI context never flows sideways.** Context flows from screen → AI inference, never from app A → app B. This prevents the surveillance model that ad-funded platforms depend on.
- **The capability list is the audit trail.** A technically literate user — or a community — can review any extension's capability requests and understand its blast radius.

---

## 8. AI as a First-Class Citizen

AI is not an app on this platform. It is a system service — like networking or storage — that any component can request access to, subject to capability grants. The OS provides inference routing. What models run, where inference happens, and what data is shared stays entirely in the user's hands.

### 8.1 Inference Tiers

| Tier | Description |
|------|-------------|
| **On-Device** (`ai:inference:local`) | Quantized models (GGUF) running via llama.cpp with Vulkan compute. Works offline. Nothing leaves the device. Ideal for personal context: screen content, messages, documents. AMD RDNA2 (Steam Deck target) handles 7B Q4 models respectably. |
| **Local Network** (`ai:inference:lan`) | User's home server, NAS, or desktop. Reachable via mDNS/Avahi. Dramatically more capable: 70B+ models, image generation. Trusted network tier — no internet required. |
| **Remote** (`ai:inference:remote`) | Any OpenAI-compatible endpoint, user-configured. Opt-in only. The OS never phones home to any cloud by default. The user controls which endpoint, if any. |

*[ GRAPHIC: AI Routing Diagram — component calls navigator.ai → capability check → routing daemon → branch to on-device / LAN / remote, with trust boundary indicators ]*

### 8.2 The navigator.ai API

The shell exposes a JavaScript API that components use to request inference. The API surface is intentionally close to the W3C Prompt API proposal, making the platform ahead of the curve rather than inventing a proprietary interface.

```js
const result = await navigator.ai.complete({
  prompt: 'Summarize the selected text',
  context: ['screen', 'clipboard'],  // requires capability grants
  model: 'local/preferred'           // routing hint, not a hard requirement
});
```

### 8.3 Model Registry

The system ships a curated model manifest — a JSON file describing available models with their size, capabilities, and source (HuggingFace, local paths, etc.). The manifest is just a URL. Users can add third-party registries exactly like apt sources. No gatekeeping.

Onboarding presents a human-readable model selection: "What do you want AI to help with?" The OS recommends a model based on answers and available storage. Users can also point at an existing LAN endpoint (e.g. Ollama on a home server) discovered via mDNS.

> **Key Principle:** AI should be a system service, not a platform. Every major OS vendor is currently using AI as a lock-in vector. This system inverts that: AI capability is infrastructure, like networking — open, composable, and replaceable.

---

## 9. Hardware Strategy

### 9.1 Primary Development Target: Steam Deck

The Steam Deck running mainline Linux is the initial hardware target. This choice is driven by driver quality, not specs.

| Component | Notes |
|-----------|-------|
| GPU (AMD RDNA2) | Excellent open driver support via Mesa/RADV. Vulkan compute available for local AI inference without ROCm. No firmware blobs required for core functionality. |
| CPU (Zen 2 APU) | x86_64, well-supported by mainline Linux. No driver concerns. |
| Input | Physical controls map cleanly to a mobile-ish UI. Touch input available via display. |
| Wi-Fi / BT | Standard peripherals with upstream kernel driver support. |
| Modem / Camera | Explicitly out of scope for the initial target. This keeps the driver surface tractable. |

*[ GRAPHIC: Hardware Target Map — Steam Deck vs. RK3588 comparison with driver status indicators ]*

### 9.2 The Open Driver Principle

Hardware is selected based on driver openness first, specs second. The landscape for ARM phones is complicated: Qualcomm Adreno has historically required firmware blobs; Mali has Panfrost but coverage lags new generations; modems are almost universally proprietary blobs. The Steam Deck sidesteps most of this.

Community-designed hardware like the PinePhone was explicitly built with open driver support as a constraint — the same discipline applied here to hardware selection.

### 9.3 Long-Term: RK3588 ARM Port

Once the architecture is stable on x86_64/Steam Deck, the compositor is ported to ARM targeting the RK3588 SoC. This chip has a dedicated NPU for inference — meaning on-device AI gets a dedicated fast path that doesn't compete with the GPU. The web shell layer is expected to port without significant rework, since it's already architecture-independent.

---

## 10. Prior Art & Differentiation

| Project | Relationship |
|---------|-------------|
| **Firefox OS / Boot to Gecko (2013–2016)** | The most direct ancestor. Gaia UI was entirely HTML/CSS/JS; no SDK required. Killed by Mozilla in 2016 for commercial reasons, not technical failure. Key lesson: distribution and hardware partnerships matter as much as architecture. |
| **Capyloon (2022–present)** | Built by Firefox OS alumni. Uses Gecko engine. Leans toward IPFS and decentralized identity rather than standard web components. App model uses content-addressed bundles, not URL-installable components. |
| **Greenfield** | Wayland compositor implemented in HTML5/WASM. Proves the "web as compositor" concept is viable. Not a mobile OS — a proof-of-concept for the architectural approach. |
| **Phosh / PostmarketOS** | Active and healthy Linux mobile ecosystem. Philosophically opposed: bets on GTK/GNOME native toolkits, not web tech. Different answer to the same question. |
| **ChromeOS** | Proves the "web renderer as shell" thesis at scale. Entirely proprietary infrastructure, Google-controlled. The existence proof without the values. |

### 10.1 What Makes This Distinct

No existing project combines all of the following:

- Thin Rust/native compositor (not Gecko-based, not GTK-based)
- Web renderer as the primary shell surface — not an app runtime embedded in a native shell
- Standard web components as the extension and widget model
- Capability-based, declarative, human-readable permissions
- PWAs installable by URL with no central gatekeeper
- AI as a system service with local-first, tiered inference routing

---

## 11. Milestones & Build Sequence

Success is defined as a working proof of concept the author uses daily. The milestones are ordered to deliver the most credible demonstration of the thesis as early as possible.

| Milestone | Description |
|-----------|-------------|
| **M0 — Hello World** | Rust compositor running. Web renderer renders a static HTML page fullscreen on the Steam Deck. No UI, just proof the foundation works. Target: days. |
| **M1 — Web Shell** | Basic shell web components mounted: status bar, launcher grid, gesture navigation. No PWAs yet. Target: weeks. |
| **M2 — First PWA** | A PWA launches from the launcher. Runs, closes, returns to home screen. Touch input works. Target: weeks. |
| **M3 — First Extension** | One web component extension installs via URL. Appears in the shell. Demonstrates the extension model. **This is the thesis proven.** |
| **M4 — Prototype Alpha** | Full home screen launcher with all expected shell components. Wi-Fi settings. Lock screen. No widgets, no advanced AI, but usable day-to-day. |
| **M5 — AI Integration** | Local model selected at setup. `navigator.ai` available to components. AI writing assistant as a reference extension. |
| **M6 — Daily Driver** | Stable enough for the author to use as a primary device. Extension ecosystem seeded. Documentation for other developers. |

> **Sequencing Principle:** Each milestone is a credible demo, not just a development checkpoint. M3 — web component installs via URL, appears in shell — is the moment where the entire architectural thesis is demonstrably true. Everything after M3 is refinement.

---

## 12. Funding & Sustainability

This project is not VC-fundable and should not try to be. The right comparison is Mastodon, KDE, or postmarketOS — projects that matter to a community and sustain themselves through that community's support.

### 12.1 Funding Paths

| Path | Notes |
|------|-------|
| **Grants (near-term)** | NLnet Foundation is the primary target. They fund privacy-respecting, open web, Linux-ecosystem projects. They funded Phosh, postmarketOS, and similar. Amounts: €5k–€50k. EU NGI (Next Generation Internet) programs fund through NLnet. |
| **Sponsorships** | GitHub Sponsors, Open Collective. Realistic at $500–$5k/month with a genuine user community. Works best when there's a visible individual behind the project. |
| **Aligned hardware companies** | Pine64, Purism, Framework, and similar companies have direct incentive to fund upstream work that makes open hardware more capable. Less systematic, more relationship-driven. |
| **Foundation model (long-term)** | Linux Foundation or a dedicated 501(c)(3). Unlocks larger corporate sponsorships because companies can write them off. KDE and GNOME operate this way. |

### 12.2 What Makes This Fundable

- Values alignment with NLnet's mission: privacy-respecting, open standards, EU-friendly.
- Clear architectural thesis: not "another Linux phone OS" but a specific claim about web components as the right extension model.
- "Unexploitable by design" is a verifiable property of the architecture, not just marketing copy.

> **Bottom Line:** The realistic ceiling for this project is a small foundation supported by grants, individual sponsors, and hardware-aligned companies. That's enough to sustain meaningful development. It is not a path to a startup exit, nor should it be.

---

*End of Document — brambleberryOS Design v0.1 Draft*
