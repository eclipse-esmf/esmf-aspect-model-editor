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

import {
  ConfirmDialogEnum,
  ConfirmDialogPort,
  ModelSessionFacade,
  ModelSourcesStore,
  ReferenceReport,
  TabsStore,
  WorkspaceFacade,
} from '@ame/domain';
import {
  LanguageTranslationService,
  NotificationsService,
  OtherWindowsModelsService,
  TauriSignalsService,
  viewportSafeWidth,
} from '@ame/shared';
import {HttpErrorResponse} from '@angular/common/http';
import {inject, Injectable, signal} from '@angular/core';
import {MatDialog} from '@angular/material/dialog';
import {catchError, finalize, map, Observable, of, switchMap} from 'rxjs';
import {FileStatus, SidebarStateService} from '../../sidebar-state.service';
import {
  ClearWorkspaceDialogComponent,
  ClearWorkspaceDialogData,
  ClearWorkspaceDialogResult,
  ClearWorkspaceOption,
} from './clear-workspace-dialog.component';
import {ReferencesDialogComponent, ReferencesDialogData} from './references-dialog.component';

/** Splits a workspace namespace key `org.example:1.0.0` into namespace and version. */
export function splitNamespaceKey(namespaceKey: string): {namespace: string; version: string} {
  const index = namespaceKey.lastIndexOf(':');
  return index < 0
    ? {namespace: namespaceKey, version: ''}
    : {namespace: namespaceKey.substring(0, index), version: namespaceKey.substring(index + 1)};
}

/** Why a file, a namespace version or the workspace cannot be deleted right now. */
export type DeletionBlockReason = 'busy' | 'empty' | 'openHere' | 'openElsewhere' | 'readOnly';

/**
 * Deletes files, namespace versions or the whole workspace.
 *
 * Files and namespaces are only deleted if no other workspace file uses their elements (incoming references).
 * The backend checks this again when deleting, so a 409 response is shown the same way as a blocked check.
 */
@Injectable({providedIn: 'root'})
export class WorkspaceDeletionService {
  private readonly workspaceApi = inject(WorkspaceFacade);
  private readonly confirmDialog = inject(ConfirmDialogPort);
  private readonly matDialog = inject(MatDialog);
  private readonly sidebarService = inject(SidebarStateService);
  private readonly loadedFiles = inject(ModelSessionFacade);
  private readonly tabsStore = inject(TabsStore);
  private readonly notifications = inject(NotificationsService);
  private readonly translate = inject(LanguageTranslationService);
  private readonly tauriSignals = inject(TauriSignalsService);
  private readonly otherWindows = inject(OtherWindowsModelsService);
  private readonly modelSources = inject(ModelSourcesStore);

  /** True while references are checked or something is deleted. */
  public readonly busy = signal(false);

  /** Whether a file of the namespace version is open in a tab of this window. */
  public isNamespaceOpen(namespaceKey: string): boolean {
    const files = this.sidebarService.namespacesState.namespaces()[namespaceKey] ?? [];
    return this.tabsStore.entities().some(tab => tab.namespace === namespaceKey && files.some(file => file.name === tab.file));
  }

  /** Whether the file is open in a tab of this window. */
  public isFileOpen(namespaceKey: string, fileName: string): boolean {
    return (
      this.sidebarService.isCurrentFile(namespaceKey, fileName) ||
      this.tabsStore.entities().some(tab => tab.namespace === namespaceKey && tab.file === fileName)
    );
  }

  /** Whether any workspace file is open in a tab of this window. */
  public hasOpenWorkspaceModels(): boolean {
    const namespaces = this.sidebarService.namespacesState.namespaces();
    return Object.keys(namespaces).some(namespaceKey => this.isNamespaceOpen(namespaceKey));
  }

  public workspaceFileCount(workspace?: string): number {
    return Object.values(this.sidebarService.namespacesState.namespaces()).reduce(
      (count, files) => count + files.filter(file => this.isWritable(file) && (!workspace || file.source?.path === workspace)).length,
      0,
    );
  }

  public isReadOnly(file: FileStatus | undefined): boolean {
    return !!file?.source?.readOnly;
  }

  /** Why the file cannot be deleted right now, or null if it can. */
  public fileBlockReason(namespaceKey: string, fileName: string): DeletionBlockReason | null {
    const file = this.sidebarService.namespacesState.namespaces()[namespaceKey]?.find(entry => entry.name === fileName);
    if (this.isReadOnly(file)) return 'readOnly';
    if (this.busy()) return 'busy';
    if (this.isFileOpen(namespaceKey, fileName)) return 'openHere';
    if (this.otherWindows.isFileOpen(namespaceKey, fileName)) return 'openElsewhere';
    return null;
  }

  /** Why the namespace version cannot be deleted right now, or null if it can. */
  public namespaceBlockReason(namespaceKey: string): DeletionBlockReason | null {
    const files = this.sidebarService.namespacesState.namespaces()[namespaceKey] ?? [];
    if (files.length && files.every(file => this.isReadOnly(file))) return 'readOnly';
    if (this.busy()) return 'busy';
    if (this.isNamespaceOpen(namespaceKey)) return 'openHere';
    if (this.otherWindows.isNamespaceOpen(namespaceKey)) return 'openElsewhere';
    return null;
  }

  /** Why the workspace cannot be cleared right now, or null if it can. */
  public clearBlockReason(): DeletionBlockReason | null {
    if (this.busy()) return 'busy';
    if (this.workspaceFileCount() === 0) return 'empty';
    if (this.hasOpenWorkspaceModels()) return 'openHere';
    if (this.otherWindows.hasOpenModels()) return 'openElsewhere';
    return null;
  }

  /** Tooltip explaining a block reason, empty if nothing blocks. */
  public blockReasonText(kind: 'file' | 'namespace' | 'clear', reason: DeletionBlockReason | null): string {
    if (!reason) return '';
    const key = reason === 'busy' || reason === 'readOnly' ? reason : `${kind}${reason.charAt(0).toUpperCase()}${reason.slice(1)}`;
    return this.t(`sidebar.deletion.reason.${key}`);
  }

  /** Checks the references of a file, asks for confirmation and deletes it. Emits whether it was deleted. */
  public deleteFile(namespaceKey: string, file: FileStatus): Observable<boolean> {
    const {namespace, version} = splitNamespaceKey(namespaceKey);
    const workspace = this.workspaceOf([file]);
    return this.check(this.workspaceApi.getReferences(namespace, version, file.name, workspace), 'file', file.name).pipe(
      switchMap(deletable =>
        !deletable
          ? of(ConfirmDialogEnum.cancel)
          : this.confirmDialog.open({
              phrases: [
                this.t('confirmDialog.deleteFile.phrase1', {fileName: file.name}),
                this.translate.language.confirmDialog.deleteFile.phrase2,
              ],
              title: this.translate.language.confirmDialog.deleteFile.title,
            }),
      ),
      switchMap(confirm =>
        confirm !== ConfirmDialogEnum.ok
          ? of(false)
          : this.run(this.workspaceApi.deleteAspectModel(file.aspectModelUrn), 'file', file.name).pipe(
              map(deleted => {
                if (deleted) {
                  this.forgetDeletedFiles({[namespaceKey]: [file]}, this.sidebarService.selection.isSelected(namespaceKey, file.name));
                }
                return deleted;
              }),
            ),
      ),
    );
  }

  /** Checks the references of a namespace version, asks for confirmation and deletes it. Emits whether it was deleted. */
  public deleteNamespace(namespaceKey: string): Observable<boolean> {
    const {namespace, version} = splitNamespaceKey(namespaceKey);
    const files = (this.sidebarService.namespacesState.namespaces()[namespaceKey] ?? []).filter(file => this.isWritable(file));
    const workspace = this.workspaceOf(files);
    const t = this.t.bind(this);

    return this.check(this.workspaceApi.getReferences(namespace, version, undefined, workspace), 'namespace', namespaceKey).pipe(
      switchMap(deletable =>
        !deletable
          ? of(ConfirmDialogEnum.cancel)
          : this.confirmDialog.open({
              phrases: [
                t('sidebar.deletion.namespace.phrase1', {name: namespaceKey}),
                t('sidebar.deletion.namespace.phrase2', {count: files.length}),
                t('sidebar.deletion.namespace.phrase3'),
              ],
              title: t('sidebar.deletion.namespace.title'),
              okButtonText: t('sidebar.deletion.namespace.ok'),
              closeButtonText: t('sidebar.deletion.clear.cancel'),
            }),
      ),
      switchMap(confirm =>
        confirm !== ConfirmDialogEnum.ok
          ? of(false)
          : this.run(this.workspaceApi.deleteNamespace(namespace, version, workspace), 'namespace', namespaceKey).pipe(
              map(deleted => {
                if (deleted) {
                  this.notifications.success({title: t('sidebar.deletion.namespace.success', {name: namespaceKey})});
                  this.forgetDeletedFiles({[namespaceKey]: files}, this.sidebarService.selection.namespace === namespaceKey);
                }
                return deleted;
              }),
            ),
      ),
    );
  }

  /** Asks for a typed confirmation and deletes all Aspect Models of the workspace. Emits whether it was cleared. */
  public clearWorkspace(): Observable<boolean> {
    const t = this.t.bind(this);
    const workspaces: ClearWorkspaceOption[] = this.modelSources.hasMultipleWorkspaces()
      ? this.modelSources.workspaces().map(source => ({
          path: source.path,
          name: source.name,
          defaultWorkspace: source.defaultWorkspace,
          fileCount: this.workspaceFileCount(source.path),
        }))
      : [];

    return this.matDialog
      .open<ClearWorkspaceDialogComponent, ClearWorkspaceDialogData, ClearWorkspaceDialogResult>(ClearWorkspaceDialogComponent, {
        data: {fileCount: this.workspaceFileCount(), workspaces, selected: this.modelSources.defaultWorkspace()},
        width: viewportSafeWidth(560),
      })
      .afterClosed()
      .pipe(
        switchMap(result => {
          if (!result) return of(false);
          this.busy.set(true);
          return this.workspaceApi.clearWorkspace(result.backup, result.workspace).pipe(
            map(cleared => {
              this.notifications.success({
                title: t('sidebar.deletion.clear.success'),
                message: cleared.backupCreated
                  ? t('sidebar.deletion.clear.successBackup', {count: cleared.deletedFiles})
                  : t('sidebar.deletion.clear.successMessage', {count: cleared.deletedFiles}),
              });
              this.forgetDeletedFiles(this.filesOfWorkspace(result.workspace), true);
              return true;
            }),
            catchError(error => {
              this.notifyFailure(error);
              return of(false);
            }),
            finalize(() => this.busy.set(false)),
          );
        }),
      );
  }

  private isWritable(file: FileStatus): boolean {
    return !this.isReadOnly(file);
  }

  private workspaceOf(files: FileStatus[]): string | undefined {
    const paths = new Set(files.map(file => (file.source?.type === 'workspace' ? file.source.path : undefined)));
    return paths.size === 1 ? [...paths][0] : undefined;
  }

  private filesOfWorkspace(workspace?: string): Record<string, FileStatus[]> {
    return Object.fromEntries(
      Object.entries(this.sidebarService.namespacesState.namespaces())
        .map(([namespaceKey, files]) => [
          namespaceKey,
          files.filter(file => this.isWritable(file) && (!workspace || file.source?.path === workspace)),
        ])
        .filter(([, files]) => files.length),
    );
  }

  /** Emits whether it may be deleted; shows why not otherwise. Never emits true if the check failed. */
  private check(check$: Observable<ReferenceReport>, kind: ReferencesDialogData['kind'], name: string): Observable<boolean> {
    this.busy.set(true);
    return check$.pipe(
      switchMap(report => (report.deletable ? of(true) : this.showReferences(kind, name, report))),
      catchError(error => {
        this.notifications.error({
          title: this.t('sidebar.deletion.failed'),
          message: this.t('sidebar.deletion.checkFailed') + this.errorDetails(error),
        });
        return of(false);
      }),
      finalize(() => this.busy.set(false)),
    );
  }

  /** Runs the delete request. A 409 with a reference report (references changed meanwhile) is shown like a blocked check. */
  private run(delete$: Observable<unknown>, kind: ReferencesDialogData['kind'], name: string): Observable<boolean> {
    this.busy.set(true);
    return delete$.pipe(
      map(() => true),
      catchError(error => {
        const report = this.referenceReportOf(error);
        if (report) {
          return this.showReferences(kind, name, report);
        }
        this.notifyFailure(error);
        return of(false);
      }),
      finalize(() => this.busy.set(false)),
    );
  }

  private showReferences(kind: ReferencesDialogData['kind'], name: string, report: ReferenceReport): Observable<false> {
    return this.matDialog
      .open<ReferencesDialogComponent, ReferencesDialogData>(ReferencesDialogComponent, {
        data: {kind, name, report},
        width: viewportSafeWidth(640),
      })
      .afterClosed()
      .pipe(map(() => false as const));
  }

  private referenceReportOf(error: unknown): ReferenceReport | null {
    const body = (error as HttpErrorResponse)?.error;
    return (error as HttpErrorResponse)?.status === 409 && Array.isArray(body?.references) ? (body as ReferenceReport) : null;
  }

  private notifyFailure(error: unknown): void {
    this.notifications.error({
      title: this.t('sidebar.deletion.failed'),
      message: this.errorDetails(error).trim(),
    });
  }

  private errorDetails(error: unknown): string {
    const message = (error as HttpErrorResponse)?.error?.error?.message ?? (error as Error)?.message;
    return message ? ` ${message}` : '';
  }

  private t(key: string, params?: Record<string, unknown>): string {
    return this.translate.translateService.translate(key, params);
  }

  /** Forgets the loaded content of deleted files, resets the selection if it was deleted and reloads the workspace. */
  private forgetDeletedFiles(filesByNamespace: Record<string, FileStatus[]>, selectionDeleted: boolean): void {
    Object.entries(filesByNamespace).forEach(([namespaceKey, files]) =>
      files.forEach(file => this.loadedFiles.removeFile(`${namespaceKey}:${file.name}`)),
    );
    if (selectionDeleted) {
      this.sidebarService.selection.reset();
    }
    this.refreshWorkspace();
  }

  private refreshWorkspace(): void {
    this.sidebarService.namespacesState.clear();
    this.sidebarService.workspace.refresh();
    this.tauriSignals.call('requestRefreshWorkspaces');
  }
}
