import type { DomainConfig, DomainInput } from './types';

export type SiteKind = 'php' | 'static' | 'proxy';
export interface SiteDraft { domain: string; projectPath: string; port: string; providerId: string; kind: SiteKind; spa: boolean; projectId: string }

export function newDraft(values: Pick<SiteDraft, 'domain' | 'projectPath' | 'port' | 'providerId'> & Partial<SiteDraft>): SiteDraft {
  return { kind: 'php', spa: false, projectId: '', ...values };
}
export function draftOf(config: DomainConfig): SiteDraft {
  const target = config.target ?? { kind: 'php' };
  return newDraft({
    domain: config.domain, projectPath: config.projectPath, port: String(config.port), providerId: config.providerId,
    kind: target.kind, spa: target.kind === 'static' && target.spa, projectId: target.kind === 'proxy' ? target.projectId : '',
  });
}
/** PHP se envía sin `target`: es el valor por defecto del núcleo. */
export function toInput(draft: SiteDraft): DomainInput {
  const base = { domain: draft.domain, projectPath: draft.projectPath, port: Number(draft.port), providerId: draft.providerId };
  if (draft.kind === 'static') return { ...base, target: { kind: 'static', spa: draft.spa } };
  if (draft.kind === 'proxy') return { ...base, target: { kind: 'proxy', projectId: draft.projectId } };
  return base;
}
