// Thème de l'interface : Système (suit Windows), Clair ou Sombre.
export type ChoixTheme = "systeme" | "clair" | "sombre";

const CLE = "interface.theme";
const media = window.matchMedia("(prefers-color-scheme: dark)");

class Theme {
  choix = $state<ChoixTheme>((localStorage.getItem(CLE) as ChoixTheme | null) ?? "systeme");

  constructor() {
    this.appliquer();
    media.addEventListener("change", () => this.appliquer());
  }

  choisir(choix: ChoixTheme) {
    this.choix = choix;
    localStorage.setItem(CLE, choix);
    this.appliquer();
  }

  appliquer() {
    const sombre = this.choix === "sombre" || (this.choix === "systeme" && media.matches);
    document.documentElement.dataset.theme = sombre ? "sombre" : "clair";
  }
}

export const theme = new Theme();
