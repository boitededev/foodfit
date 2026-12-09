import { Controller } from "@hotwired/stimulus";
import { store, MEALS, defaultMeal } from "../store.js";
import { toast } from "../toast.js";

const EAN = /^[0-9]{8,14}$/;

// Recherche d'un aliment (code-barre, nom ou scan caméra) et ajout au journal.
export default class extends Controller {
  static targets = [
    "query", "results", "status", "recent",
    "detail", "name", "brand", "image", "per100", "grams", "meal", "preview",
    "searchButton", "scanButton", "scanDialog", "video",
  ];

  connect() {
    this.food = null;
    MEALS.forEach((m) => this.mealTarget.add(new Option(m.label, m.id)));
    if (!("BarcodeDetector" in window) || !navigator.mediaDevices?.getUserMedia) {
      this.scanButtonTarget.hidden = true;
    }
    this.updateOnline = this.updateOnline.bind(this);
    window.addEventListener("online", this.updateOnline);
    window.addEventListener("offline", this.updateOnline);
    this.updateOnline();
    this.renderRecent();
  }

  disconnect() {
    window.removeEventListener("online", this.updateOnline);
    window.removeEventListener("offline", this.updateOnline);
    this.stopScan();
  }

  // Hors ligne : la recherche Open Food Facts est coupée, les récents restent utilisables.
  updateOnline() {
    const offline = !navigator.onLine;
    this.searchButtonTarget.disabled = offline;
    this.scanButtonTarget.disabled = offline;
    if (offline) this.setStatus("Hors ligne : recherche indisponible, les aliments récents restent ajoutables.");
    else if (this.statusTarget.textContent.startsWith("Hors ligne")) this.setStatus("");
  }

  async submit(e) {
    e.preventDefault();
    const q = this.queryTarget.value.trim();
    if (!q) return;
    this.closeDetail();
    if (EAN.test(q)) return this.lookup(q);
    this.setStatus("");
    this.skeleton();
    try {
      const foods = await this.fetchJSON(`/api/food/search?q=${encodeURIComponent(q)}`);
      this.setStatus(
        foods.length === 0 ? "Aucun produit trouvé avec des calories renseignées. Essaie un autre nom ou le code-barre."
        : foods.length === 1 ? "1 résultat"
        : `${foods.length} résultats`,
      );
      this.renderList(this.resultsTarget, foods);
    } catch (err) {
      this.resultsTarget.replaceChildren();
      this.setStatus(err.message);
    }
  }

  async lookup(ean) {
    this.closeDetail();
    this.setStatus("");
    this.skeleton(1);
    try {
      const food = await this.fetchJSON(`/api/food/ean/${ean}`);
      this.resultsTarget.replaceChildren();
      this.select(food);
    } catch (err) {
      this.resultsTarget.replaceChildren();
      this.setStatus(err.message);
    }
  }

  // Lignes fantômes pendant le chargement.
  skeleton(n = 3) {
    this.resultsTarget.replaceChildren(
      ...Array.from({ length: n }, () => {
        const li = document.createElement("li");
        li.className = "skeleton";
        li.setAttribute("aria-hidden", "true");
        li.innerHTML = "<span></span><span><i></i><i></i></span>";
        return li;
      }),
    );
  }

  async fetchJSON(url) {
    let res;
    try {
      res = await fetch(url);
    } catch {
      throw new Error("Open Food Facts est injoignable. Vérifie la connexion puis relance la recherche.");
    }
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error ?? `Erreur ${res.status}`);
    return data;
  }

  setStatus(text) {
    this.statusTarget.textContent = text;
  }

  renderList(container, foods) {
    const tpl = document.getElementById("food-item");
    container.replaceChildren(
      ...foods.map((f) => {
        const el = tpl.content.firstElementChild.cloneNode(true);
        el.querySelector("[data-name]").textContent = f.name;
        el.querySelector("[data-meta]").textContent = [f.brand, `${Math.round(f.kcal100g)} kcal/100 g`].filter(Boolean).join(", ");
        const img = el.querySelector("img");
        if (f.image) img.src = f.image;
        else img.remove();
        el.addEventListener("click", () => this.select(f));
        return el;
      }),
    );
  }

  renderRecent() {
    const foods = store.recentFoods;
    this.recentTarget.hidden = foods.length === 0;
    this.renderList(this.recentTarget.querySelector("ul"), foods);
  }

  select(food) {
    this.food = food;
    this.nameTarget.textContent = food.name;
    this.brandTarget.textContent = food.brand ? `${food.brand},` : "";
    this.per100Target.textContent = `${Math.round(food.kcal100g)} kcal / 100 g`;
    this.imageTarget.hidden = !food.image;
    if (food.image) this.imageTarget.src = food.image;
    this.gramsTarget.value = food.servingGrams > 0 ? Math.round(food.servingGrams) : 100;
    this.mealTarget.value = defaultMeal();
    this.detailTarget.hidden = false;
    // La liste disparaît le temps de choisir la quantité : la fiche reste sous les yeux.
    this.resultsTarget.hidden = true;
    this.recentTarget.hidden = true;
    this.updatePreview();
    this.detailTarget.scrollIntoView({ block: "nearest", behavior: "smooth" });
    this.gramsTarget.focus({ preventScroll: true });
    this.gramsTarget.select();
  }

  closeDetail() {
    this.food = null;
    this.detailTarget.hidden = true;
    this.resultsTarget.hidden = false;
    this.recentTarget.hidden = store.recentFoods.length === 0;
  }

  updatePreview() {
    const g = Number(this.gramsTarget.value);
    this.previewTarget.textContent = this.food && g > 0 ? `${Math.round((this.food.kcal100g * g) / 100)} kcal` : "—";
  }

  add(e) {
    e.preventDefault();
    const grams = Number(this.gramsTarget.value);
    if (!this.food || !(grams > 0)) return;
    store.addEntry(this.food, grams, this.mealTarget.value);
    toast(`${this.food.name} ajouté, ${Math.round((this.food.kcal100g * grams) / 100)} kcal`);
    this.closeDetail();
    this.resultsTarget.replaceChildren();
    this.queryTarget.value = "";
    this.setStatus("");
    this.renderRecent();
  }

  // Annuler revient à la liste de résultats, sans refaire la recherche.
  cancel() {
    this.closeDetail();
  }

  // --- Scan du code-barre avec la caméra (BarcodeDetector : Chrome/Android) ---

  async scan() {
    try {
      this.stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } });
    } catch {
      this.setStatus("Accès à la caméra refusé");
      return;
    }
    this.videoTarget.srcObject = this.stream;
    this.scanDialogTarget.showModal();
    try {
      await this.videoTarget.play();
    } catch {
      this.stopScan();
      this.setStatus("La caméra n'a pas pu démarrer. Saisis le code-barre à la main.");
      return;
    }
    const detector = new BarcodeDetector({ formats: ["ean_13", "ean_8", "upc_a", "upc_e"] });
    const tick = async () => {
      if (!this.stream) return;
      try {
        const [code] = await detector.detect(this.videoTarget);
        if (code?.rawValue) {
          this.stopScan();
          this.queryTarget.value = code.rawValue;
          this.lookup(code.rawValue);
          return;
        }
      } catch {
        /* image pas encore prête */
      }
      this.scanTimer = setTimeout(tick, 250);
    };
    tick();
  }

  stopScan() {
    clearTimeout(this.scanTimer);
    this.stream?.getTracks().forEach((t) => t.stop());
    this.stream = null;
    if (this.hasScanDialogTarget && this.scanDialogTarget.open) this.scanDialogTarget.close();
  }
}
