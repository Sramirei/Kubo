import { version } from '../package.json';
import { useEffect, useRef, useState } from 'react';
import { Activity, ArrowRight, Box, ChevronDown, Code2, Database, Folder, Globe, Home,
  LockKeyhole, Monitor, Play, RefreshCw, Search, Settings2, ShieldCheck, Square, Wrench } from 'lucide-react';
import { inspectEnvironment } from './features/diagnostics/client';
import type { InspectEnvironment } from './features/diagnostics/types';
import { useDiagnostics } from './features/diagnostics/useDiagnostics';
import { ServiceCard } from './features/diagnostics/ServiceCard';

const sections = [
  { name: 'Inicio', icon: Home, description: 'Tu entorno de desarrollo, en un solo lugar.' },
  { name: 'Proyectos', icon: Folder, description: 'Tus proyectos, sin cambiar la forma en que trabajas.' },
  { name: 'Bases de datos', icon: Database, description: 'Un espacio para tus datos locales.' },
  { name: 'Catálogo', icon: Box, description: 'Las herramientas que necesita tu próximo proyecto.' },
  { name: 'Lenguajes', icon: Code2, description: 'Los runtimes que encontramos en tu equipo.' },
  { name: 'Dominios locales', icon: Globe, description: 'Direcciones simples para tus proyectos locales.' },
  { name: 'Herramientas', icon: Wrench, description: 'Conoce el estado de tu entorno.' },
  { name: 'Configuración', icon: Settings2, description: 'Local, privado y bajo tu control.' },
] as const;
type Section = typeof sections[number]['name'];

const upcoming: Partial<Record<Section, string>> = {
  Proyectos: 'Podrás registrar carpetas y configurar cómo arrancan tus proyectos. Tus archivos seguirán en su lugar.',
  'Bases de datos': 'El explorador de conexiones, las consultas y los respaldos llegarán por adaptadores, empezando por MySQL y SQLite.',
  Catálogo: 'La instalación gráfica incluirá origen, integridad, permisos y progreso. Todavía no se descargan herramientas.',
  'Dominios locales': 'Los dominios .test tendrán resolución local y cambios reversibles con tu consentimiento.',
};

export function App({ inspect = inspectEnvironment }: { inspect?: InspectEnvironment }) {
  const [page, setPage] = useState<Section>('Inicio');
  const [query, setQuery] = useState('');
  const search = useRef<HTMLInputElement>(null);
  const diagnostics = useDiagnostics(inspect);
  const selected = sections.find(section => section.name === page)!;
  const CurrentIcon = selected.icon;
  const services = diagnostics.report?.services.filter(service =>
    (page !== 'Lenguajes' || service.kind === 'runtime') &&
    `${service.name} ${service.port ?? ''}`.toLocaleLowerCase().includes(query.toLocaleLowerCase().trim())) ?? [];
  const detected = services.filter(service => service.binaryStatus === 'detected').length;

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault(); search.current?.focus();
      }
      if (event.key === 'Escape') setQuery('');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  function navigate(next: Section) { setPage(next); setQuery(''); }

  const diagnosticPanel = (
    <section className="panel services-panel" aria-labelledby="services-title">
      <div className="panel-heading"><div className="panel-title"><ChevronDown size={18} aria-hidden="true" />
        <h2 id="services-title">{page === 'Lenguajes' ? 'Runtimes' : 'Servicios y runtimes'}</h2>
        {diagnostics.status === 'ready' && <span className="count">{detected} detectados</span>}</div>
        <div className="group-actions" title="El control de procesos gestionados llegará en la fase 2">
          <button disabled><Play size={14} aria-hidden="true" />Iniciar todo</button>
          <button disabled><Square size={13} aria-hidden="true" />Detener todo</button>
        </div>
      </div>
      {diagnostics.status === 'loading' && <div className="diagnostic-message" role="status"><RefreshCw size={22} className="spinning" aria-hidden="true" /><h3>Revisando tu entorno</h3><p>Buscando ejecutables y comprobando puertos locales.</p></div>}
      {diagnostics.status === 'error' && <div className="diagnostic-message error" role="alert"><Monitor size={27} aria-hidden="true" /><h3>El diagnóstico no está disponible</h3><p>{diagnostics.error}</p><button onClick={() => void diagnostics.refresh()}><RefreshCw size={15} aria-hidden="true" />Reintentar</button></div>}
      {diagnostics.status === 'ready' && (services.length ? <div className="services-grid">{services.map(service => <ServiceCard key={service.id} service={service} />)}</div> : <div className="diagnostic-message"><Search size={24} aria-hidden="true" /><h3>No hay coincidencias</h3><p>Prueba otro nombre o borra la búsqueda.</p></div>)}
      <div className="panel-note"><ShieldCheck size={16} aria-hidden="true" /><span>Solo lectura. Un puerto abierto no confirma qué servicio lo utiliza.</span></div>
    </section>
  );

  return <div className="app-shell">
    <a className="skip-link" href="#main">Ir al contenido</a>
    <aside className="sidebar"><div className="brand"><span className="brand-mark"><img src="/brand/symbol.png" alt="" width="32" height="36" /></span><span>Kubo</span><span className="version-pill">0.1</span></div>
      <nav aria-label="Navegación principal">{sections.map(({ name, icon: Icon }) => <button key={name} onClick={() => navigate(name)} aria-current={page === name ? 'page' : undefined} title={name}><Icon size={20} aria-hidden="true" /><span>{name}</span></button>)}</nav>
      <div className="sidebar-note"><span className="local-icon"><LockKeyhole size={18} aria-hidden="true" /></span><strong>Tu equipo. Tu entorno.</strong><p>Todo empieza aquí, en local.</p><span>Sin cuentas · Sin nube obligatoria</span></div>
      <div className="sidebar-footer"><span className="status-dot" />Kubo · En desarrollo</div>
    </aside>
    <div className="workspace"><header className="toolbar"><label className="search"><Search size={17} aria-hidden="true" /><input ref={search} type="search" aria-label="Buscar servicios" placeholder="Buscar servicios o puertos…" value={query} onChange={event => {
        setQuery(event.target.value); if (!['Inicio', 'Lenguajes', 'Herramientas'].includes(page)) setPage('Inicio');
      }} /><kbd>⌘ / Ctrl K</kbd></label><span className="toolbar-local"><LockKeyhole size={13} aria-hidden="true" />Local</span>
      <button className="icon-button" aria-label="Actualizar diagnóstico" title="Actualizar diagnóstico" disabled={diagnostics.status === 'loading'} onClick={() => void diagnostics.refresh()}><RefreshCw size={17} aria-hidden="true" /></button></header>
      <main id="main" tabIndex={-1}><div className="page-heading"><div><span className="eyebrow">ESPACIO DE TRABAJO LOCAL</span><h1>{page === 'Inicio' ? 'Todo listo para crear.' : page}</h1><p>{selected.description}</p></div><span className="phase-pill">Fase 1 · Fundaciones</span></div>
        {['Inicio', 'Lenguajes', 'Herramientas'].includes(page) ? <>{diagnosticPanel}
          {page === 'Inicio' && <><div className="overview-grid"><section className="panel recent-projects"><div className="panel-heading"><div className="panel-title"><Folder size={20} aria-hidden="true" /><h2>Proyectos recientes</h2></div><button className="text-button" onClick={() => navigate('Proyectos')}>Ver proyectos <ArrowRight size={15} aria-hidden="true" /></button></div><div className="empty-projects"><Folder size={30} strokeWidth={1.3} aria-hidden="true" /><h3>Un espacio para tus ideas</h3><p>El registro de proyectos llegará en la fase 3.<br />Tus carpetas permanecen bajo tu control.</p></div></section>
          <section className="panel environment"><div className="panel-title"><Activity size={20} aria-hidden="true" /><h2>Este entorno</h2></div><dl><div><dt>Plataforma</dt><dd>{diagnostics.report ? `${diagnostics.report.platform} · ${diagnostics.report.architecture}` : 'Sin verificar'}</dd></div><div><dt>Última revisión</dt><dd>{diagnostics.report ? new Date(diagnostics.report.inspectedAt).toLocaleTimeString('es', { hour: '2-digit', minute: '2-digit' }) : 'Pendiente'}</dd></div><div><dt>Modo</dt><dd>Diagnóstico de solo lectura</dd></div></dl><p className="quiet-note">Sin telemetría ni conexiones a servicios remotos.</p></section></div>
          <div className="quick-grid">{(['Bases de datos', 'Catálogo', 'Dominios locales'] as const).map(name => { const item = sections.find(section => section.name === name)!; const Icon = item.icon; return <button className="quick-card" key={name} onClick={() => navigate(name)}><div><Icon size={24} strokeWidth={1.5} aria-hidden="true" /><ArrowRight size={17} aria-hidden="true" /></div><h2>{name}</h2><p>{item.description}</p><span>Explorar lo que viene</span></button>; })}</div></>}
          {page === 'Herramientas' && <section className="panel explanatory"><h2>Qué revisa Kubo</h2><p>Instalaciones existentes, versiones y puertos locales. Se ejecutan únicamente sondas de versión y disponibilidad con argumentos fijos y tiempo limitado. No se leen credenciales ni se arrancan, detienen o modifican servicios externos.</p></section>}
        </> : page === 'Configuración' ? <section className="panel settings"><div className="panel-title"><ShieldCheck size={23} aria-hidden="true" /><h2>Privacidad desde el inicio</h2></div><p>Kubo funciona en tu equipo, sin cuentas ni telemetría. Esta fase no guarda preferencias ni modifica archivos del sistema.</p><dl><div><dt>Versión</dt><dd>{version} · Desarrollo</dd></div><div><dt>Plataformas objetivo</dt><dd>macOS y Linux</dd></div><div><dt>Licencia</dt><dd>MIT · Código abierto</dd></div></dl></section> : <section className="panel upcoming"><span className="upcoming-icon"><CurrentIcon size={34} strokeWidth={1.4} aria-hidden="true" /></span><span className="badge">Disponible en una próxima fase</span><h2>Un entorno que crece contigo</h2><p>{upcoming[page]}</p><button onClick={() => navigate('Inicio')}>Volver al inicio <ArrowRight size={15} aria-hidden="true" /></button></section>}
        <footer className="content-footer"><img src="/favicon-32.png" alt="" width="14" height="14" /><span>Hecho para crear, en local.</span><span>Gratuito · Open source</span></footer>
      </main>
    </div>
  </div>;
}
