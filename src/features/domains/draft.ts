// Folder handed over from Proyectos to the new-domain form.
let pending: string | undefined;
export function requestDomainDraft(path: string) { pending = path; }
export function takeDomainDraft() { const path = pending; pending = undefined; return path; }
