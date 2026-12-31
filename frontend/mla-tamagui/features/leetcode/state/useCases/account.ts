import type { Handler, Message } from '@lib/use-case';

import type { LeetCodePorts, LoginCaptureStatus, UserStatusResult } from '../../domain/ports';

type Gateway = Pick<LeetCodePorts, 'gateway'>;

export type LoadLoginStatus = Message<'LoadLoginStatus', Promise<UserStatusResult>>;
export const loadLoginStatusHandler: Handler<LoadLoginStatus, Gateway> = (_, { gateway }) => gateway.userStatus();

/** Whether the backend is waiting for a login it can capture. */
export type LoadCaptureStatus = Message<'LoadCaptureStatus', Promise<LoginCaptureStatus>>;
export const loadCaptureStatusHandler: Handler<LoadCaptureStatus, Gateway> = (_, { gateway }) => gateway.loginCaptureStatus();
