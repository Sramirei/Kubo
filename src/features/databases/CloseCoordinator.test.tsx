import {act,render,screen,fireEvent,waitFor} from '@testing-library/react';
import {beforeEach,expect,it,vi} from 'vitest';
import {DatabaseCloseCoordinator,useDatabaseCloseGuard} from './CloseCoordinator';
const native=vi.hoisted(()=>({handler:null as null|((event:{preventDefault():void})=>Promise<void>),destroy:vi.fn().mockResolvedValue(undefined),listen:vi.fn()}));
vi.mock('@tauri-apps/api/core',()=>({isTauri:()=>true,invoke:vi.fn()}));
vi.mock('@tauri-apps/api/window',()=>({getCurrentWindow:()=>({destroy:native.destroy,onCloseRequested:(handler:typeof native.handler)=>{native.handler=handler;native.listen();return Promise.resolve(()=>{});}})}));
beforeEach(()=>{native.handler=null;native.destroy.mockClear();native.listen.mockClear();});
function Guard({busy=false,close}:{busy?:boolean;close:()=>Promise<void>}){useDatabaseCloseGuard({label:'SQLite fixture',busy,dirty:false},close);return null;}
it('blocks automatic destroy and asks once even when the database page is hidden',async()=>{
  const close=vi.fn().mockResolvedValue(undefined);render(<div hidden><DatabaseCloseCoordinator><Guard busy close={close}/></DatabaseCloseCoordinator></div>);
  const event={preventDefault:vi.fn()};let pending!:Promise<void>;act(()=>{pending=native.handler!(event);});
  expect(event.preventDefault).toHaveBeenCalled();expect(await screen.findByRole('dialog',{name:'Confirmar operación'})).toBeVisible();
  fireEvent.click(screen.getByRole('button',{name:'Cancelar'}));await act(async()=>{await pending;});
  expect(close).not.toHaveBeenCalled();expect(native.destroy).not.toHaveBeenCalled();expect(native.listen).toHaveBeenCalledTimes(1);
});
it('awaits all engine shutdown callbacks before destroying the window',async()=>{
  let finish!:()=>void;const first=vi.fn(()=>new Promise<void>(resolve=>{finish=resolve;})),second=vi.fn().mockResolvedValue(undefined);
  render(<DatabaseCloseCoordinator><Guard close={first}/><Guard close={second}/></DatabaseCloseCoordinator>);
  let pending!:Promise<void>;act(()=>{pending=native.handler!({preventDefault:vi.fn()});});
  await waitFor(()=>expect(first).toHaveBeenCalled());expect(native.destroy).not.toHaveBeenCalled();
  await act(async()=>{finish();await pending;});expect(second).toHaveBeenCalled();expect(native.destroy).toHaveBeenCalledTimes(1);
});
it('keeps the app open if a motor cannot stop its work',async()=>{
  const close=vi.fn().mockRejectedValue(new Error('fixture: sigue activa'));
  render(<DatabaseCloseCoordinator><Guard close={close}/></DatabaseCloseCoordinator>);
  await act(async()=>{await native.handler!({preventDefault:vi.fn()});});
  expect(await screen.findByRole('alert')).toHaveTextContent('sigue activa');expect(native.destroy).not.toHaveBeenCalled();
});
