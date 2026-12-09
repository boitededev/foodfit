import { Application } from "@hotwired/stimulus";
import FoodController from "./controller/food_controller.js";
import TrackerController from "./controller/tracker_controller.js";
import ThemeController from "./controller/theme_controller.js";

const app = Application.start();
app.register("food", FoodController);
app.register("tracker", TrackerController);
app.register("theme", ThemeController);

if ("serviceWorker" in navigator) {
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("/sw.js").catch((err) => console.warn("Service worker :", err));
  });
}
