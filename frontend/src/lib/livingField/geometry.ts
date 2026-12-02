import {defaults} from './settings';
export type Values=Readonly<Record<string,unknown>>;
export function setting(values:Values,key:keyof typeof defaults):number {return Number(values[`field.${key}`]??defaults[key]);}
