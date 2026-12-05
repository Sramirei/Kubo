import {Installer} from './features/installer/Installer';
import {ServicesPanel} from './features/services/ServicesPanel';
import {requestServiceConnection} from './features/services/types';
import {AgentSettings} from './features/agents/AgentSettings';
import {openAgentProposal} from './features/agents/ProposalInbox';
import { version } from '../package.json';
import { useEffect, useRef, useState } from 'react';
import { Activity, ArrowRight, Box, ChevronDown, Code2, Database, Folder, Globe, Home,
  Monitor, RefreshCw, Search, Settings2, ShieldCheck, Wrench } from 'lucide-react';
import { inspectEnvironment } from './features/diagnostics/client';
import type { InspectEnvironment } from './features/diagnostics/types';
import { useDiagnostics } from './features/diagnostics/useDiagnostics';
import { ServiceCard } from './features/diagnostics/ServiceCard';
import { Tooltip } from './Tooltip';
import { DomainWorkspace } from './features/domains/DomainWorkspace';
import { DatabaseHub } from './features/databases/DatabaseHub';

const sections = [
  { name: 'Inicio', icon: Home, description: 'Consulta las instalaciones detectadas, sus versiones y los puertos locales.' },
  { name: 'Proyectos', icon: Folder, description: 'Registro y configuración de proyectos locales. Todavía no disponible.' },
  { name: 'Bases de datos', icon: Database, description: 'Administra PostgreSQL, SQLite, MySQL/MariaDB y MongoDB locales: datos, estructura, consultas y respaldos.' },
  { name: 'Catálogo', icon: Box, description: 'Instala componentes verificados y prepara instancias propias con el asistente.' },
  { name: 'Lenguajes', icon: Code2, description: 'Consulta los lenguajes y runtimes instalados y sus versiones.' },
  { name: 'Dominios locales', icon: Globe, description: 'Publica proyectos PHP o HTML en dominios locales. Para .test, revisa y aplica la resolución con autorización del sistema.' },
  { name: 'Herramientas', icon: Wrench, description: 'Revisa las instalaciones, puertos y el alcance del diagnóstico.' },
  { name: 'Configuración', icon: Settings2, description: 'Consulta la versión, las plataformas compatibles y la licencia de Kubo.' },
] as const;
type Section = typeof sections[number]['name'];

const upcoming: Partial<Record<Section, string>> = {
  Proyectos: 'El registro de carpetas y la configuración de arranque de proyectos todavía no están disponibles.',


};

export function App({ inspect = inspectEnvironment }: { inspect?: InspectEnvironment }) {
  const [page, setPage] = useState<Section>('Inicio');
  const [query, setQuery] = useState('');
  const search = useRef<HTMLInputElement>(null);
  const diagnostics = useDiagnostics(inspect);
  const selected = sections.find(section => section.name === page)!;
  const CurrentIcon = selected.icon;
  const services = diagnostics.report?.services.filter(service =>
    (page !== 'Inicio' || service.binaryStatus === 'detected') &&
    (page !== 'Lenguajes' || service.kind === 'runtime') &&
    `${service.name} ${service.port ?? ''}`.toLocaleLowerCase().includes(query.toLocaleLowerCase().trim())) ?? [];
  const detected = services.filter(service => service.binaryStatus === 'detected').length;
  const noInstallations = page === 'Inicio' && diagnostics.report?.services.every(service => service.binaryStatus !== 'detected');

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

      </div>
      {diagnostics.status === 'loading' && <div className="diagnostic-message" role="status"><RefreshCw size={22} className="spinning" aria-hidden="true" /><h3>Revisando tu entorno</h3><p>Buscando ejecutables y comprobando puertos locales.</p></div>}
      {diagnostics.status === 'error' && <div className="diagnostic-message error" role="alert"><Monitor size={27} aria-hidden="true" /><h3>El diagnóstico no está disponible</h3><p>{diagnostics.error}</p><Tooltip content="Volver a buscar instalaciones y comprobar los puertos locales."><button onClick={() => void diagnostics.refresh()}><RefreshCw size={15} aria-hidden="true" />Reintentar</button></Tooltip></div>}
      {diagnostics.status === 'ready' && (services.length ? <div className="services-grid">{services.map(service => <ServiceCard key={service.id} service={service} />)}</div> : <div className="diagnostic-message"><Search size={24} aria-hidden="true" /><h3>{noInstallations ? 'No se detectaron herramientas instaladas' : 'No hay coincidencias'}</h3><p>{noInstallations ? 'Actualiza el diagnóstico después de instalar una herramienta.' : 'Prueba otro nombre o borra la búsqueda.'}</p></div>)}
      <div className="panel-note"><ShieldCheck size={16} aria-hidden="true" /><span>Solo lectura. Un puerto abierto no confirma qué servicio lo utiliza.</span></div>
    </section>
  );

  return <div className="app-shell">
    <a className="skip-link" href="#main">Ir al contenido</a>
    <aside className="sidebar"><div className="brand"><span className="brand-mark"><img src="/brand/symbol.png" alt="" width="32" height="36" /></span><span>Kubo</span></div>
      <nav aria-label="Navegación principal">{sections.map(({ name, icon: Icon, description }) => <Tooltip key={name} content={description} placement="right"><button onClick={() => navigate(name)} aria-label={name} aria-current={page === name ? 'page' : undefined}><Icon size={20} aria-hidden="true" /><span>{name}</span></button></Tooltip>)}</nav>
    </aside>
    <div className="workspace"><header className="toolbar"><label className="search"><Search size={17} aria-hidden="true" /><Tooltip content={page === 'Bases de datos' ? 'Filtra tablas por nombre o esquema. ⌘K o Ctrl+K enfoca la búsqueda.' : page==='Dominios locales'?'Filtra dominios por nombre, carpeta o puerto.': 'Filtra los servicios por nombre o puerto. Atajo: ⌘K o Ctrl+K; Escape borra la búsqueda.'} className="search-field-tooltip"><input ref={search} type="search" aria-label={page==='Catálogo'?'Buscar componentes':page === 'Bases de datos' ? 'Buscar tablas' : page === 'Dominios locales'?'Buscar dominios':'Buscar servicios'} placeholder={page==='Catálogo'?'Buscar componentes…':page === 'Bases de datos' ? 'Buscar tablas…' : page === 'Dominios locales'?'Buscar dominios o proyectos…':'Buscar servicios o puertos…'} value={query} onChange={event => {
        setQuery(event.target.value);
      }} /></Tooltip><kbd>⌘ / Ctrl K</kbd></label>
      <Tooltip className="refresh-tooltip" content={diagnostics.status === 'loading' ? 'Revisando instalaciones y puertos locales…' : 'Volver a detectar instalaciones, versiones y disponibilidad de los puertos.'}><button className="icon-button" aria-label="Actualizar diagnóstico" disabled={diagnostics.status === 'loading'} onClick={() => void diagnostics.refresh()}><RefreshCw size={17} aria-hidden="true" /></button></Tooltip></header>
      <main id="main" tabIndex={-1}><div className="page-heading"><h1>{page}</h1></div>
        <Installer catalog={page==='Catálogo'} query={page==='Catálogo'?query:''} onDone={()=>navigate('Inicio')} onView={()=>navigate('Catálogo')}/>
        <div hidden={page !== 'Bases de datos'}><DatabaseHub query={page === 'Bases de datos' ? query : ''} /></div>
        {page === 'Catálogo'?null:page === 'Dominios locales'?<DomainWorkspace query={query}/>: page === 'Bases de datos' ? null : ['Inicio', 'Lenguajes', 'Herramientas'].includes(page) ? <>{page==='Inicio'&&<ServicesPanel onConnect={config=>{navigate('Bases de datos');requestServiceConnection(config);}}/>}{diagnosticPanel}
          {page === 'Inicio' && <><div className="overview-grid"><section className="panel recent-projects"><div className="panel-heading"><div className="panel-title"><Folder size={20} aria-hidden="true" /><h2>Proyectos recientes</h2></div><Tooltip content="Abrir la sección de proyectos y consultar su disponibilidad."><button className="text-button" onClick={() => navigate('Proyectos')}>Ver proyectos <ArrowRight size={15} aria-hidden="true" /></button></Tooltip></div><div className="empty-projects"><Folder size={30} strokeWidth={1.3} aria-hidden="true" /><p>El registro de proyectos todavía no está disponible.</p></div></section>
          <section className="panel environment"><div className="panel-title"><Activity size={20} aria-hidden="true" /><h2>Este entorno</h2></div><dl><div><dt>Plataforma</dt><dd>{diagnostics.report ? `${diagnostics.report.platform} · ${diagnostics.report.architecture}` : 'Sin verificar'}</dd></div><div><dt>Última revisión</dt><dd>{diagnostics.report ? new Date(diagnostics.report.inspectedAt).toLocaleTimeString('es', { hour: '2-digit', minute: '2-digit' }) : 'Pendiente'}</dd></div><div><dt>Modo</dt><dd>Diagnóstico de solo lectura</dd></div></dl></section></div>
          <div className="quick-grid">{(['Bases de datos', 'Catálogo', 'Dominios locales'] as const).map(name => { const item = sections.find(section => section.name === name)!; const Icon = item.icon; return <Tooltip key={name} className="quick-tooltip" content={item.description}><button className="quick-card" aria-label={name} onClick={() => navigate(name)}><div><Icon size={24} strokeWidth={1.5} aria-hidden="true" /><ArrowRight size={17} aria-hidden="true" /></div><h2>{name}</h2></button></Tooltip>; })}</div></>}
          {page === 'Herramientas' && <section className="panel explanatory"><h2>Qué revisa Kubo</h2><p>Comprueba las instalaciones existentes, sus versiones y los puertos locales. No lee credenciales ni inicia, detiene o modifica servicios externos.</p></section>}
        </> : page === 'Configuración' ? <><section className="panel settings"><div className="panel-title"><ShieldCheck size={23} aria-hidden="true" /><h2>Información de la aplicación</h2></div><p>Las preferencias todavía no están disponibles. El diagnóstico no modifica archivos del sistema.</p><dl><div><dt>Versión</dt><dd>{version}</dd></div><div><dt>Plataformas objetivo</dt><dd>macOS y Linux</dd></div><div><dt>Licencia</dt><dd>MIT · Código abierto</dd></div></dl></section><AgentSettings onOpened={proposal=>{navigate('Bases de datos');openAgentProposal(proposal);}}/></> : <section className="panel upcoming"><span className="upcoming-icon"><CurrentIcon size={34} strokeWidth={1.4} aria-hidden="true" /></span><p>{upcoming[page]}</p><Tooltip content="Volver al diagnóstico de instalaciones y puertos."><button onClick={() => navigate('Inicio')}>Volver al inicio <ArrowRight size={15} aria-hidden="true" /></button></Tooltip></section>}
      </main>
    </div>
  </div>;
}
