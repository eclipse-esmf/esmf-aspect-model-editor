/*
 * Copyright (c) 2026 Robert Bosch Manufacturing Solutions GmbH
 *
 * See the AUTHORS file(s) distributed with this work for
 * additional information regarding authorship.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * SPDX-License-Identifier: MPL-2.0
 */

import {Observable} from 'rxjs';
import {GithubSourceConfig, GithubSourceStatus, GithubTokenStatus, ModelSource, WorkspaceConfig} from '../model-api';

export abstract class ModelSourcesPort {
  abstract getConfig(): Observable<WorkspaceConfig>;
  abstract getSources(): Observable<ModelSource[]>;
  abstract addWorkspace(path: string): Observable<WorkspaceConfig>;
  abstract removeWorkspace(path: string): Observable<WorkspaceConfig>;

  abstract getGithubStatuses(): Observable<GithubSourceStatus[]>;
  abstract addGithubSource(source: GithubSourceConfig): Observable<GithubSourceStatus>;
  abstract updateGithubSource(id: string, source: GithubSourceConfig): Observable<GithubSourceStatus>;
  abstract removeGithubSource(id: string): Observable<GithubSourceStatus[]>;
  abstract checkGithubSource(source: GithubSourceConfig): Observable<GithubSourceStatus>;
  abstract syncGithubSource(source: GithubSourceConfig): Observable<GithubSourceStatus>;

  abstract canStoreTokens(): boolean;
  abstract getTokenStatus(host: string): Observable<GithubTokenStatus | null>;
  abstract setToken(host: string, token: string): Observable<GithubTokenStatus | null>;
  abstract deleteToken(host: string): Observable<void>;

  abstract canPickDirectory(): boolean;
  abstract pickDirectory(title?: string): Observable<string | null>;
}
