// Identité de l'application : nom affiché et préfixe des clés de stockage
// local (`fabsbp.theme.v1`, `fabsbp.section.*`…).

export const APP_ID = 'fabsbp';
export const APP_NAME = 'FabSBP';

/** Clé du stockage local, préfixée par l'application. */
export const storageKey = (key: string) => `${APP_ID}.${key}`;
