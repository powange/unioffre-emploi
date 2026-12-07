import { invoke } from "@tauri-apps/api/core";
import type { Cadre, EtatService, LienRecherche, ReglagesNatifs, ServiceApi, Source } from "./types";
import type { AFaire, AnnonceBrute, Bilan, Entreprise, ResultatService, DocumentVue, NatureDocument, PieceJointe, Analyse, CarteSuivi, InfosApp, OffreVue, ResultatImport, StatutCandidature, StatutOffre } from "./types";

/** Vrai quand l'interface tourne dans l'appli (et non dans un simple navigateur). */
export const dansTauri = "__TAURI_INTERNALS__" in window;

export const api = {
  infos: () => invoke<InfosApp>("infos_app"),
  rechercher: (requete: string) => invoke<OffreVue[]>("rechercher_offres", { requete }),
  analyserUrl: (url: string) => invoke<Analyse>("analyser_url", { url }),
  analyserTexte: (texte: string, url: string | null) => invoke<AnnonceBrute>("analyser_texte", { texte, url }),
  importer: (annonce: AnnonceBrute) => invoke<ResultatImport>("importer_annonce", { annonce }),
  lireOffre: (id: number) => invoke<OffreVue>("lire_offre", { id }),
  modifierOffre: (id: number, annonce: AnnonceBrute) => invoke<void>("modifier_offre", { id, annonce }),
  changerStatut: (id: number, statut: StatutOffre) => invoke<void>("changer_statut", { id, statut }),
  supprimer: (id: number) => invoke<void>("supprimer_offre", { id }),
  fusionnerOffres: (gardee: number, absorbee: number) => invoke<void>("fusionner_offres", { gardee, absorbee }),
  ignorerSemblable: (offreId: number, semblableId: number) => invoke<void>("ignorer_semblable", { offreId, semblableId }),
  chercherDoublons: () => invoke<number>("chercher_doublons"),
  separerAnnonce: (annonceId: number) => invoke<number>("separer_annonce", { annonceId }),
  cartesSuivi: () => invoke<CarteSuivi[]>("cartes_suivi"),
  suivreOffre: (offreId: number) => invoke<number>("suivre_offre", { offreId }),
  deplacerCandidature: (id: number, statut: StatutCandidature) => invoke<void>("deplacer_candidature", { id, statut }),
  completerCandidature: (
    id: number,
    postuleeLe: string | null,
    canal: string | null,
    note: string | null,
    entretienLe: string | null,
  ) => invoke<void>("completer_candidature", { id, postuleeLe, canal, note, entretienLe }),
  noterRelance: (id: number) => invoke<void>("noter_relance", { id }),
  aFaire: () => invoke<AFaire>("a_faire"),
  bilan: () => invoke<Bilan>("bilan"),
  documents: () => invoke<DocumentVue[]>("documents"),
  ajouterDocument: (
    nature: NatureDocument,
    titre: string,
    fichier: { nomFichier: string; contenu: string } | null,
    url: string | null,
  ) =>
    invoke<number>("ajouter_document", {
      nature, titre, nomFichier: fichier?.nomFichier ?? null, contenu: fichier?.contenu ?? null, url,
    }),
  nouvelleVersionDocument: (id: number, nomFichier: string, contenu: string) =>
    invoke<number>("nouvelle_version_document", { id, nomFichier, contenu }),
  renommerDocument: (id: number, titre: string) => invoke<void>("renommer_document", { id, titre }),
  supprimerDocument: (id: number) => invoke<void>("supprimer_document", { id }),
  ouvrirDocument: (id: number) => invoke<void>("ouvrir_document", { id }),
  joindreDocuments: (candidatureId: number, documents: number[]) =>
    invoke<void>("joindre_documents", { candidatureId, documents }),
  piecesJointes: (candidatureId: number) => invoke<PieceJointe[]>("pieces_jointes", { candidatureId }),
  exporterCandidatures: () => invoke<string>("exporter_candidatures"),
  ficheEntreprise: (nom: string) => invoke<Entreprise[]>("fiche_entreprise", { nom }),
  chercherApi: (motsCles: string, lieu: string, rayon: number) =>
    invoke<ResultatService[]>("chercher_api", { motsCles, lieu, rayon }),
  retirerDuSuivi: (id: number) => invoke<void>("retirer_du_suivi", { id }),
  lireReglages: () => invoke<ReglagesNatifs>("lire_reglages"),
  ecrireReglages: (reglages: ReglagesNatifs) => invoke<void>("ecrire_reglages", { reglages }),
  liensPlateformes: (motsCles: string, lieu: string, rayon?: number) =>
    invoke<LienRecherche[]>("liens_plateformes", { motsCles, lieu, rayon: rayon ?? null }),
  ouvrirNavigateur: (url: string, cadre: Cadre) => invoke<void>("ouvrir_navigateur", { url, cadre }),
  placerNavigateur: (cadre: Cadre) => invoke<void>("placer_navigateur", { cadre }),
  masquerNavigateur: () => invoke<void>("masquer_navigateur"),
  fermerNavigateur: () => invoke<void>("fermer_navigateur"),
  precedentNavigateur: () => invoke<void>("precedent_navigateur"),
  importerPageAffichee: () => invoke<void>("importer_page_affichee"),
  effacerDonneesNavigation: () => invoke<void>("effacer_donnees_navigation"),
  etatCles: () => invoke<EtatService[]>("etat_cles"),
  enregistrerCle: (service: ServiceApi, champ: string, valeur: string) =>
    invoke<void>("enregistrer_cle", { service, champ, valeur }),
  testerCle: (service: ServiceApi) => invoke<string>("tester_cle", { service }),
  logoPlateforme: (source: Source) => invoke<string | null>("logo_plateforme", { source }),
  sauvegarderAvantMaj: () => invoke<string>("sauvegarder_base"),
};

/** Lit un fichier choisi par l'utilisateur et le renvoie en base64 (sans l'en-tête data:). */
export function lireFichier(f: File): Promise<{ nomFichier: string; contenu: string }> {
  return new Promise((ok, ko) => {
    const r = new FileReader();
    r.onload = () => ok({ nomFichier: f.name, contenu: String(r.result).split(",", 2)[1] ?? "" });
    r.onerror = () => ko(r.error);
    r.readAsDataURL(f);
  });
}
