import { Controller } from "@hotwired/stimulus";
import { store, summary, today, parseDate, MEALS, profileBurn } from "../store.js";
import { toast } from "../toast.js";

const fmt = new Intl.NumberFormat("fr-FR");
const dec = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2 });
const pct = new Intl.NumberFormat("fr-FR", { style: "percent" });
const kcal = (n) => (n == null ? "—" : `${fmt.format(Math.round(n))} kcal`);
const VIEWS = ["bilan", "add", "journal"];
const USER_KEY = "fitfood:user";

// Bilan du jour (consommé / dépensé / déficit vs objectif), journal, onglets et lien Google Health.
export default class extends Controller {
  static targets = [
    "dateLabel", "nextDay", "offline", "welcome", "account", "accountName",
    "consumed", "burned", "burnedLabel", "burnedHint", "deficit", "deficitLabel", "deficitHint",
    "remaining", "remainingLabel", "remainingHint", "progress",
    "goal", "manual", "manualField",
    "googleConnect", "googleConnected", "googleUnavailable", "googleError", "refreshButton",
    "journal", "empty", "journalCount", "tab",
    "beam", "panLeft", "panRight",
    "profile", "profileSummary", "profileResult", "weight", "height", "age", "sex", "activity",
  ];

  connect() {
    this.render = this.render.bind(this);
    this.updateOnline = this.updateOnline.bind(this);
    window.addEventListener("fitfood:change", this.render);
    window.addEventListener("online", this.updateOnline);
    window.addEventListener("offline", this.updateOnline);
    this.goalTarget.value = store.goal;
    this.fillProfile();
    this.handleOAuthReturn();
    this.updateOnline();
    this.render();
    this.loadStatus();
    // La balance part à plat et s'incline une fois la page affichée.
    requestAnimationFrame(() => requestAnimationFrame(() => {
      this.swung = true;
      this.render();
    }));
  }

  disconnect() {
    window.removeEventListener("fitfood:change", this.render);
    window.removeEventListener("online", this.updateOnline);
    window.removeEventListener("offline", this.updateOnline);
  }

  // --- onglets (mobile) ---

  show({ params: { view } }) {
    if (!VIEWS.includes(view)) return;
    this.element.dataset.view = view;
    this.tabTargets.forEach((t, i) => {
      if (VIEWS[i] === view) t.setAttribute("aria-current", "page");
      else t.removeAttribute("aria-current");
    });
    window.scrollTo({ top: 0 });
    if (view === "add" && matchMedia("(min-width: 960px)").matches) {
      document.getElementById("query")?.focus();
    }
  }

  // --- navigation entre les jours ---

  prev() {
    store.shiftDate(-1);
    this.refresh();
  }
  next() {
    if (store.date >= today()) return;
    store.shiftDate(1);
    this.refresh();
  }
  goToday() {
    store.setDate(today());
    this.refresh();
  }

  // --- réglages ---

  setGoal() {
    store.setGoal(Number(this.goalTarget.value));
    this.goalTarget.value = store.goal;
  }
  setManual() {
    store.setManualBurned(Number(this.manualTarget.value));
  }

  // --- profil (Mifflin-St Jeor) ---

  fillProfile() {
    const p = store.profile;
    this.weightTarget.value = p.weight ?? "";
    this.heightTarget.value = p.height ?? "";
    this.ageTarget.value = p.age ?? "";
    this.sexTarget.value = p.sex ?? "";
    this.activityTarget.value = String(p.activity ?? 1.2);
  }

  setProfile() {
    const n = (t) => (t.value === "" ? null : Number(t.value));
    store.setProfile({
      weight: n(this.weightTarget),
      height: n(this.heightTarget),
      age: n(this.ageTarget),
      sex: this.sexTarget.value,
      activity: Number(this.activityTarget.value),
    });
  }

  renderProfile(s) {
    const p = store.profile;
    const r = profileBurn();
    if (!r) {
      const missing = [!p.weight && "poids", !p.height && "taille", !p.age && "âge", !p.sex && "sexe"].filter(Boolean);
      this.profileSummaryTarget.textContent = "Pour estimer ta dépense sans Google Health";
      this.profileResultTarget.replaceChildren();
      if (missing.length < 4) this.profileResultTarget.append(this.calcNote(`Il manque : ${missing.join(", ")}.`));
      this.manualTarget.placeholder = "2300";
      return;
    }
    this.profileSummaryTarget.textContent = `Base ${kcal(r.bmr)}, journée ${kcal(r.total)}`;
    this.manualTarget.placeholder = String(r.total);

    const signed = (n) => (n < 0 ? `− ${dec.format(-n)}` : `+ ${dec.format(n)}`);
    const male = p.sex === "male";
    const activity = this.activityTarget.selectedOptions[0]?.textContent.split(",")[0] ?? "";
    const parts = [
      this.calcBlock("Métabolisme de base, formule de Mifflin-St Jeor", [
        [`10 × ${dec.format(p.weight)} kg`, dec.format(10 * p.weight)],
        [`6,25 × ${dec.format(p.height)} cm`, signed(6.25 * p.height)],
        [`5 × ${dec.format(p.age)} ans`, signed(-5 * p.age)],
        [male ? "Constante homme" : "Constante femme", signed(male ? 5 : -161)],
        ["Métabolisme de base", kcal(r.bmr), true],
      ]),
      this.calcBlock("Dépense de la journée", [
        [`Activité ${activity.toLowerCase()}`, `× ${(p.activity ?? 1.2).toLocaleString("fr-FR")}`],
        ["Dépense par jour", kcal(r.total), true],
      ]),
    ];

    // Jour en cours : ce que Google a mesuré + la part du profil d'ici minuit.
    const proj = s?.projection;
    if (proj?.method === "profile") {
      const at = new Date(store.day(store.date).google.fetchedAt);
      const left = proj.rest / r.total;
      parts.push(this.calcBlock(`Aujourd'hui, actualisé à ${at.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}`, [
        ["Mesuré par Google Health", kcal(s.burnedSoFar)],
        [`${kcal(r.total)} × ${pct.format(left)} de journée restante`, `+ ${kcal(proj.rest)}`],
        ["Dépense estimée", kcal(proj.total), true],
      ]));
    } else if (s?.source !== "google" && s?.source !== "manual") {
      parts.push(this.calcNote("Utilisée comme dépense les jours sans Google Health ni saisie manuelle."));
    }
    this.profileResultTarget.replaceChildren(...parts);
  }

  calcBlock(title, rows) {
    const box = document.createElement("div");
    box.className = "calc";
    const h = document.createElement("p");
    h.className = "calc-title";
    h.textContent = title;
    const dl = document.createElement("dl");
    for (const [label, value, total] of rows) {
      const row = document.createElement("div");
      if (total) row.className = "calc-total";
      const dt = document.createElement("dt");
      dt.textContent = label;
      const dd = document.createElement("dd");
      dd.textContent = value;
      row.append(dt, dd);
      dl.append(row);
    }
    box.append(h, dl);
    return box;
  }

  calcNote(text) {
    const n = document.createElement("p");
    n.className = "meta";
    n.textContent = text;
    return n;
  }

  // --- réseau ---

  updateOnline() {
    const offline = !navigator.onLine;
    this.offlineTarget.hidden = !offline;
    this.refreshButtonTarget.disabled = offline;
    if (!offline && this.status === null) this.loadStatus();
  }

  // --- Google Health ---

  handleOAuthReturn() {
    const params = new URLSearchParams(location.search);
    const r = params.get("google");
    if (!r) return;
    if (r === "ok") toast("Google Health connecté");
    else if (r === "refuse") toast("Connexion Google annulée", "warning");
    else if (r === "interdit") toast("Ce compte Google n'a pas accès à FitFood. Connecte-toi avec un compte autorisé.", "danger");
    else toast("La connexion à Google a échoué. Réessaie depuis le bilan.", "danger");
    history.replaceState(null, "", location.pathname);
  }

  async loadStatus() {
    try {
      const res = await fetch("/api/health/status");
      this.status = await res.json();
      // Gardé pour afficher le compte hors ligne.
      if (this.status.user) localStorage.setItem(USER_KEY, JSON.stringify(this.status.user));
      else localStorage.removeItem(USER_KEY);
    } catch {
      this.status = null; // hors ligne : on garde les valeurs en cache
    }
    this.renderAccount();
    this.renderGoogle();
    this.refresh();
  }

  async refresh() {
    if (!this.status?.connected || !navigator.onLine) return;
    const date = store.date;
    this.googleErrorTarget.hidden = true;
    this.refreshButtonTarget.disabled = true;
    try {
      const res = await fetch(`/api/health/calories?date=${date}`);
      const data = await res.json().catch(() => ({}));
      if (res.status === 401) {
        this.status.connected = false;
        this.renderGoogle();
        toast("L'accès Google Health a expiré. Touche « Reconnecter Google Health ».", "warning");
        return;
      }
      if (!res.ok) throw new Error(data.error);
      store.setGoogle(data, date);
    } catch (err) {
      const why = err instanceof TypeError || !err.message ? "connexion impossible" : err.message;
      this.googleErrorTarget.textContent = `Google Health n'a pas répondu (${why}). Les dernières valeurs connues restent affichées.`;
      this.googleErrorTarget.hidden = false;
    } finally {
      this.refreshButtonTarget.disabled = !navigator.onLine;
    }
  }

  async logout() {
    try {
      const res = await fetch("/auth/logout", { method: "POST" });
      if (!res.ok) throw new Error();
    } catch {
      toast("La déconnexion demande une connexion réseau", "danger");
      return;
    }
    localStorage.removeItem(USER_KEY);
    this.status = { ...this.status, user: null, connected: false };
    this.renderAccount();
    this.renderGoogle();
    toast("Déconnecté");
  }

  // Compte : nom dans l'en-tête, ou écran de connexion si personne n'est connecté.
  renderAccount() {
    let user = this.status?.user;
    if (this.status === null) {
      try {
        user = JSON.parse(localStorage.getItem(USER_KEY)); // hors ligne : dernier compte connu
      } catch {
        user = null;
      }
    }
    const loggedOut = this.status?.configured === true && !this.status.user;
    this.welcomeTarget.hidden = !loggedOut;
    this.element.dataset.auth = loggedOut ? "out" : "in";
    this.accountTarget.hidden = !user;
    this.accountNameTarget.textContent = user?.name ?? "";
    this.accountNameTarget.title = user?.email ?? "";
  }

  renderGoogle() {
    const s = this.status;
    this.googleConnectedTarget.hidden = !s?.connected;
    this.googleConnectTarget.hidden = !(s?.configured && s.user && !s.connected);
    this.googleUnavailableTarget.hidden = !(s && !s.configured);
    this.render();
  }

  // --- affichage ---

  render() {
    const date = store.date;
    const isToday = date === today();
    const label = parseDate(date).toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });
    this.dateLabelTarget.textContent = isToday ? `Aujourd'hui, ${label}` : label.charAt(0).toUpperCase() + label.slice(1);
    this.nextDayTarget.disabled = isToday;

    const s = summary(date);
    this.consumedTarget.textContent = kcal(s.consumed);
    this.renderBurned(s, isToday);

    // Saisie manuelle seulement si Google ne fournit rien pour ce jour.
    this.manualFieldTarget.hidden = s.source === "google";
    if (document.activeElement !== this.manualTarget) this.manualTarget.value = store.day(date).manualBurned ?? "";

    this.deficitLabelTarget.textContent = s.estimated ? "Déficit prévu" : "Déficit";
    this.deficitTarget.textContent = kcal(s.deficit);
    this.deficitTarget.classList.toggle("text-success", s.deficit != null && s.deficit >= s.goal);
    this.deficitTarget.classList.toggle("text-danger", s.deficit != null && s.deficit < 0);
    this.deficitHintTarget.textContent =
      s.deficit == null ? `Objectif : ${kcal(s.goal)}`
      : s.deficit >= s.goal ? `Objectif de ${kcal(s.goal)} ${s.estimated ? "à portée" : "atteint"}`
      : `Objectif : ${kcal(s.goal)}`;

    const ratio = s.deficit == null || s.goal <= 0 ? 0 : Math.max(0, Math.min(1, s.deficit / s.goal));
    this.progressTarget.value = ratio * 100;
    this.progressTarget.classList.toggle("progress-success", ratio >= 1);
    this.tilt(s.remaining);

    if (s.remaining == null) {
      this.remainingLabelTarget.textContent = "Reste à manger";
      this.remainingTarget.textContent = "—";
      this.remainingHintTarget.textContent = "";
    } else if (s.remaining >= 0) {
      this.remainingLabelTarget.textContent = "Reste à manger";
      this.remainingTarget.textContent = kcal(s.remaining);
      this.remainingHintTarget.textContent = s.estimated ? "d'après la dépense estimée" : "en tenant l'objectif";
    } else {
      this.remainingLabelTarget.textContent = "Au-delà de l'objectif";
      this.remainingTarget.textContent = kcal(-s.remaining);
      this.remainingHintTarget.textContent = s.deficit >= 0 ? "toujours en déficit, mais moins que prévu" : "la journée est en excédent";
    }
    this.remainingTarget.classList.toggle("text-danger", s.remaining != null && s.remaining < 0);

    this.renderProfile(s);
    this.renderJournal(date);
  }

  renderBurned(s, isToday) {
    this.burnedLabelTarget.textContent = s.estimated ? "Dépense estimée" : "Dépensé";
    this.burnedTarget.textContent = kcal(s.burned);
    const active = s.active ? `, dont ${kcal(s.active)} d'activité` : "";
    let hint;
    if (s.projection?.method === "profile") hint = `${kcal(s.burnedSoFar)} déjà, ${kcal(s.projection.rest)} d'ici minuit selon ton profil`;
    else if (s.projection) hint = `${kcal(s.burnedSoFar)} à cette heure${active}, prolongées jusqu'à minuit`;
    else if (s.source === "google") hint = `Google Health${active}${isToday ? ", journée en cours" : ""}`;
    else if (s.source === "manual") hint = "Saisie manuelle";
    else if (s.source === "profile") hint = "Calculée depuis ton profil (Mifflin-St Jeor)";
    else if (this.status?.configured) hint = "Connecte Google Health, saisis ta dépense ou remplis ton profil";
    else hint = "Saisis ta dépense ou remplis ton profil plus bas";
    this.burnedHintTarget.textContent = hint;
  }

  // Incline la balance selon le reste à manger :
  //  - il reste de la marge : le plateau « Dépensé » descend ;
  //  - objectif tout juste tenu : la balance est à plat, l'aiguille au centre du cadran ;
  //  - objectif dépassé : le plateau « Mangé » descend.
  // tanh adoucit la course : bien visible à ±200 kcal, presque au maximum vers ±800 kcal.
  tilt(remaining) {
    const r = !this.swung || remaining == null ? 0 : Math.tanh(remaining / 400);
    const a = (r * 8 * Math.PI) / 180;
    const L = 117; // distance du pivot aux crochets des plateaux (viewBox)
    const dx = L * (1 - Math.cos(a));
    const dy = L * Math.sin(a);
    this.beamTarget.style.transform = `rotate(${r * 8}deg)`;
    this.panLeftTarget.style.transform = `translate(${dx}px, ${-dy}px)`;
    this.panRightTarget.style.transform = `translate(${-dx}px, ${dy}px)`;
  }

  renderJournal(date) {
    const entries = store.day(date).entries;
    this.emptyTarget.hidden = entries.length > 0;
    this.journalCountTarget.hidden = entries.length === 0;
    this.journalCountTarget.textContent = entries.length;
    const groupTpl = document.getElementById("meal-group");
    const rowTpl = document.getElementById("entry-row");
    const groups = MEALS.map((meal) => {
      const items = entries.filter((e) => e.meal === meal.id);
      if (!items.length) return null;
      const g = groupTpl.content.firstElementChild.cloneNode(true);
      g.querySelector("[data-label]").textContent = meal.label;
      g.querySelector("[data-total]").textContent = kcal(items.reduce((s, e) => s + e.kcal, 0));
      g.querySelector("ul").append(
        ...items.map((e) => {
          const row = rowTpl.content.firstElementChild.cloneNode(true);
          row.querySelector("[data-name]").textContent = e.name;
          row.querySelector("[data-meta]").textContent = [e.brand, `${fmt.format(e.grams)} g`].filter(Boolean).join(", ");
          row.querySelector("[data-kcal]").textContent = kcal(e.kcal);
          const del = row.querySelector("button");
          del.setAttribute("aria-label", `Supprimer ${e.name}`);
          del.addEventListener("click", () => {
            store.removeEntry(e.id, date);
            toast(`${e.name} supprimé`, "success", { label: "Annuler", run: () => store.restoreEntry(e, date) });
          });
          return row;
        }),
      );
      return g;
    }).filter(Boolean);
    this.journalTarget.replaceChildren(...groups);
  }
}
