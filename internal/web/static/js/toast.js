// Toasts discrets au-dessus de la barre d'onglets.
// action (facultative) : { label, run } affiche un bouton, par exemple « Annuler ».
export function toast(message, kind = "success", action = null) {
  const box = document.getElementById("toasts");
  if (!box) return;
  const el = document.createElement("div");
  el.className = `toast toast-${kind}`;
  el.setAttribute("role", kind === "danger" ? "alert" : "status");
  const body = document.createElement("p");
  body.className = "toast-body";
  body.textContent = message;
  el.append(body);

  let timer;
  const close = () => {
    clearTimeout(timer);
    el.classList.add("toast-leaving");
    el.addEventListener("animationend", () => el.remove(), { once: true });
    setTimeout(() => el.remove(), 400); // si les animations sont coupées
  };

  if (action) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "toast-action";
    btn.textContent = action.label;
    btn.addEventListener("click", () => {
      action.run();
      close();
    });
    el.append(btn);
  }

  box.append(el);
  timer = setTimeout(close, action ? 6000 : 3500);
}
