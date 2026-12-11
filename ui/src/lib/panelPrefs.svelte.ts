// Préférences d'ouverture des sections par phase (Préparation / Exécution / Pause),
// épinglage persistant du panneau de jog (`R-038`) et ciblage direct des réglages
// depuis les explications de blocage (`R-039`).

import { storageKey } from './app';

export type CockpitPhase = 'prep' | 'running' | 'paused';
export type RevealTarget =
  | 'z_reference'
  | 'xy_origin'
  | 'homing_xy'
  | 'load_file'
  | 'alarm'
  | 'pause_reentry'
  | 'recovery'
  | 'dust'
  | 'alerts';

/** Ouvertures par défaut en mode Guidé au premier affichage de chaque phase (`R-038`). */
const GUIDED_PHASE_DEFAULTS: Record<CockpitPhase, Record<string, boolean>> = {
  prep: {
    'a.prog': true,
    'a.setup': true,
    'a.goto': true,
    'a.jog': true,
    'a.coords': true,
    'a.trust': true,
    'a.alerts': true,
  },
  running: {
    'a.prog': true,
    'a.setup': false,
    'a.goto': false,
    'a.jog': false,
    'a.coords': true,
    'a.trust': true,
    'a.alerts': true,
  },
  paused: {
    'a.prog': false,
    'a.setup': false,
    'a.goto': false,
    'a.jog': true,
    'a.coords': true,
    'a.trust': true,
    'a.alerts': true,
  },
};

const memFallback = new Map<string, string>();

function readBool(key: string): boolean | null {
  try {
    const v = localStorage.getItem(key);
    if (v === '1') return true;
    if (v === '0') return false;
  } catch {
    /* stockage indisponible : repli mémoire */
  }
  const m = memFallback.get(key);
  if (m === '1') return true;
  if (m === '0') return false;
  return null;
}

function writeBool(key: string, value: boolean) {
  const encoded = value ? '1' : '0';
  memFallback.set(key, encoded);
  try {
    localStorage.setItem(key, encoded);
  } catch {
    /* stockage indisponible */
  }
}

function removeKey(key: string) {
  memFallback.delete(key);
  try {
    localStorage.removeItem(key);
  } catch {
    /* stockage indisponible */
  }
}

class PanelPrefsStore {
  /** Incrémenté à chaque changement de préférence pour réveiller les sections réactives. */
  version = $state(0);

  /** Sections temporairement forcées ouvertes lors d'un clic sur un lien de guidage (« Revoir la référence Z »). */
  forcedOpen = $state<Record<string, number>>({});

  /** Cible brièvement mise en avant dans le panneau correspondant (`R-039`). */
  highlightTarget = $state<RevealTarget | null>(null);
  highlightNonce = $state(0);

  /** État déplié du tiroir de blocages/étapes dans le guidage (`WorkflowChecklist`). */
  guideExpanded = $state(false);

  private highlightTimer: ReturnType<typeof setTimeout> | null = null;

  private legacyKey(id: string): string {
    return storageKey(`section.${id}`);
  }

  private phaseKey(id: string, phase: CockpitPhase): string {
    return storageKey(`section.${id}.phase.${phase}`);
  }

  private pinKey(id: string): string {
    return storageKey(`section.${id}.pinned`);
  }

  isPinned(id: string): boolean {
    void this.version;
    return readBool(this.pinKey(id)) === true;
  }

  togglePin(id: string): boolean {
    const next = !this.isPinned(id);
    if (next) {
      writeBool(this.pinKey(id), true);
    } else {
      removeKey(this.pinKey(id));
    }
    this.version += 1;
    return next;
  }

  /**
   * Calcule si une section doit être ouverte selon :
   * 1. Épinglage persistant (`a.jog` épinglé ouvert d'une phase à l'autre) ;
   * 2. Ouverture demandée par un lien d'action dans la phase courante ;
   * 3. Préférence déjà mémorisée pour `(id, phase)` en mode Guidé, ou préférence globale héritée ;
   * 4. Valeur par défaut de la phase en mode Guidé (ou `fallbackDefault` en mode Expert).
   */
  isOpen(id: string, phase: CockpitPhase, expertMode: boolean, fallbackDefault = true): boolean {
    void this.version;
    if (this.isPinned(id)) return true;

    const phasePref = readBool(this.phaseKey(id, phase));
    const legacyPref = readBool(this.legacyKey(id));

    if (expertMode) {
      if (legacyPref !== null) return legacyPref;
      return fallbackDefault;
    }

    if (phasePref !== null) return phasePref;
    if (legacyPref !== null) return legacyPref;
    return GUIDED_PHASE_DEFAULTS[phase][id] ?? fallbackDefault;
  }

  setOpen(id: string, open: boolean, phase: CockpitPhase, expertMode: boolean) {
    // Si l'utilisateur replie explicitement une section épinglée, on retire l'épingle.
    if (!open && this.isPinned(id)) {
      removeKey(this.pinKey(id));
    }
    if (expertMode) {
      writeBool(this.legacyKey(id), open);
    } else {
      writeBool(this.phaseKey(id, phase), open);
    }
    this.version += 1;
  }

  /** Ouvre une section ciblée (ex. `a.setup` ou `a.alerts`) et surligne brièvement le réglage utile. */
  reveal(sectionId: string, phase: CockpitPhase, expertMode: boolean, target?: RevealTarget) {
    if (!this.isOpen(sectionId, phase, expertMode, true)) {
      this.setOpen(sectionId, true, phase, expertMode);
    }
    this.forcedOpen = { ...this.forcedOpen, [sectionId]: (this.forcedOpen[sectionId] ?? 0) + 1 };

    if (target) {
      this.highlightTarget = target;
      this.highlightNonce += 1;
      if (this.highlightTimer !== null) {
        clearTimeout(this.highlightTimer);
      }
      this.highlightTimer = setTimeout(() => {
        this.highlightTarget = null;
        this.highlightTimer = null;
      }, 2800);
    }
  }
}

export const panelPrefs = new PanelPrefsStore();
