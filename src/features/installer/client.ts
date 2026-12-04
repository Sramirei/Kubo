import {invoke} from '@tauri-apps/api/core';
import type {InstallerClient} from './types';
export const installerClient:InstallerClient={snapshot:()=>invoke('installer_snapshot'),start:input=>invoke('installer_start',{input}),cancel:id=>invoke('installer_cancel',{id}),dismiss:()=>invoke('installer_dismiss')};
