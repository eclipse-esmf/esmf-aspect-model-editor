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
  AasImportCandidate,
  AsyncApi,
  ClearWorkspaceResult,
  DiagramFormat,
  ElementLocation,
  ElementUsageReport,
  FileEntry,
  FileInformation,
  JavaClassesOptions,
  ModelApiPort,
  ModelData,
  ModelFileLocation,
  OpenApi,
  RdfModelUtil,
  ReferenceReport,
  SqlDialect,
  StoragePathResponse,
  ViolationError,
  WorkspaceStructure,
} from '@ame/domain';
import {
  APP_CONFIG,
  AppConfig,
  BackendStatusService,
  FileContentModel,
  HttpHeaderBuilder,
  LanguageTranslationService,
  RdfNamingUtil,
} from '@ame/shared';
import {HttpClient, HttpHeaders} from '@angular/common/http';
import {Injectable, inject} from '@angular/core';
import {Observable, of, throwError} from 'rxjs';
import {catchError, map, retry, switchMap, tap, timeout} from 'rxjs/operators';
import {ModelValidatorService} from './model-validator.service';

function isClientError(error: unknown): boolean {
  const status = (error as {status?: number})?.status;
  return typeof status === 'number' && status >= 400 && status < 500;
}

@Injectable({providedIn: 'root'})
export class ModelApiService implements ModelApiPort {
  private readonly backendStatus = inject(BackendStatusService);
  private readonly config: AppConfig = inject(APP_CONFIG);
  private readonly http = inject(HttpClient);
  private readonly modelValidatorService = inject(ModelValidatorService);
  private readonly translate = inject(LanguageTranslationService);

  private readonly api = this.config.api;
  private readonly requestTimeout = 60000;
  /** Resolved on every request because the desktop backend port changes after a restart. */
  private get serviceUrl(): string {
    return this.backendStatus.serviceUrl();
  }

  /** Files with unresolved references are returned as they are, so that their missing elements can be shown as placeholders. */
  fetchAspectMetaModel(aspectModelUrn: string): Observable<{content: string; sourceLocation: string | null}> {
    return this.http
      .get<{content: string; sourceLocation: string | null}>(`${this.serviceUrl}${this.api.models}`, {
        params: {ignoreMissing: true},
        headers: new HttpHeaderBuilder().withContentTypeRdfTurtle().withAspectModelUrn(aspectModelUrn).build(),
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => throwError(() => res)),
      );
  }

  /** `fileName` decides if several files of the element's namespace version declare it. */
  getElementLocation(aspectModelUrn: string, fileName?: string): Observable<ElementLocation> {
    return this.http
      .get<ElementLocation>(`${this.serviceUrl}${this.api.models}/location`, {
        headers: new HttpHeaderBuilder().withAspectModelUrn(aspectModelUrn).build(),
        params: fileName ? {fileName} : {},
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => throwError(() => res)),
      );
  }

  checkElementExists(aspectModelUrn: string, fileName: string): Observable<boolean> {
    return this.http
      .get<boolean>(`${this.serviceUrl}${this.api.models}/check-element`, {
        params: {fileName},
        headers: new HttpHeaderBuilder().withContentTypeRdfTurtle().withAspectModelUrn(aspectModelUrn).build(),
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => throwError(() => res)),
      );
  }

  fetchAllAspectMetaModel(fileEntries: Array<FileEntry>): Observable<Array<FileInformation>> {
    const params = {ignoreMissing: true};
    return this.http.post<Array<FileInformation>>(`${this.serviceUrl}${this.api.models}/batch`, fileEntries, {params}).pipe(
      timeout(this.requestTimeout),
      catchError(res => throwError(() => res)),
    );
  }

  /** `targetWorkspace` is only used for new files; existing files are saved where they are. */
  saveAspectModel(rdfContent: string, aspectModelUrn: string, absoluteModelName?: string, targetWorkspace?: string): Observable<string> {
    if (absoluteModelName && RdfNamingUtil.splitRdfIntoChunks(absoluteModelName)[2] === 'new-model.ttl') {
      return throwError(() => ({
        error: {
          message: this.translate.language.notificationService.aspectSavedDefaultModel,
        },
      }));
    }

    let headers: HttpHeaders;
    if (absoluteModelName) {
      const file = RdfNamingUtil.getFileNameFromRdf(absoluteModelName);
      headers = new HttpHeaderBuilder().withAspectModelUrn(aspectModelUrn).withFileName(file).withTargetWorkspace(targetWorkspace).build();
    } else if (targetWorkspace) {
      headers = new HttpHeaderBuilder().withTargetWorkspace(targetWorkspace).build();
    }

    return this.http
      .post(`${this.serviceUrl}${this.api.models}`, rdfContent, {
        headers,
        responseType: 'text',
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => {
          // The text response is not parsed by Angular; unwrap it like the format response, e.g. to read `unresolvedElements`.
          if (typeof res?.error === 'string') {
            try {
              res.error = JSON.parse(res.error)?.error ?? res.error;
            } catch {
              // keep the plain text
            }
          }
          return throwError(() => res);
        }),
      );
  }

  validate(rdfContent: string, sourceLocation?: string, validInfo?: boolean): Observable<Array<ViolationError>> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post<Array<ViolationError>>(`${this.serviceUrl}${this.api.models}/validate`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
      })
      .pipe(
        timeout(this.requestTimeout),
        map((data: any) => data.violationErrors),
        tap(errors => this.modelValidatorService.notifyCorrectableErrors(errors, validInfo)),
        catchError(res => {
          // e.g. missing references: the violations of an earlier validation are outdated
          this.modelValidatorService.clearViolations();
          return throwError(() => res);
        }),
      );
  }

  fetchFormatedAspectModel(rdfContent: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.models}/format`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
        responseType: 'text',
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => {
          res.error = JSON.parse(res.error)?.error;
          return throwError(() => res);
        }),
      );
  }

  importPackage(file: File, workspace?: string): Observable<any> {
    const formData = new FormData();
    formData.append('zipFile', file);

    return this.http.post(`${this.serviceUrl}${this.api.package}/import`, formData, {params: workspaceParam(workspace)});
  }

  previewAasImport(file: File, workspace?: string): Observable<AasImportCandidate[]> {
    return this.http
      .post<AasImportCandidate[]>(`${this.serviceUrl}${this.api.package}/import-aas/preview`, createAasFormData(file), {
        params: workspaceParam(workspace),
      })
      .pipe(timeout(this.requestTimeout));
  }

  importAas(file: File, workspace?: string): Observable<WorkspaceStructure> {
    return this.http
      .post<WorkspaceStructure>(`${this.serviceUrl}${this.api.package}/import-aas`, createAasFormData(file), {
        params: workspaceParam(workspace),
      })
      .pipe(timeout(this.requestTimeout));
  }

  getElementUsage(aspectModelUrn: string): Observable<ElementUsageReport> {
    return this.http
      .get<ElementUsageReport>(`${this.serviceUrl}${this.api.models}/usage`, {
        headers: new HttpHeaderBuilder().withAspectModelUrn(aspectModelUrn).build(),
      })
      .pipe(timeout(this.requestTimeout));
  }

  deleteAspectModel(aspectModelUrn: string): Observable<string> {
    return this.http
      .delete<string>(`${this.serviceUrl}${this.api.models}`, {
        headers: new HttpHeaderBuilder().withAspectModelUrn(aspectModelUrn).build(),
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => throwError(() => res)),
        // A client error (e.g. 409: still referenced) will not change on retry.
        retry({count: 3, delay: error => (isClientError(error) ? throwError(() => error) : of(true))}),
      );
  }

  getReferences(namespace: string, version: string, fileName?: string, workspace?: string): Observable<ReferenceReport> {
    const params: Record<string, string> = {namespace, version, ...(fileName ? {fileName} : {}), ...workspaceParam(workspace)};
    return this.http.get<ReferenceReport>(`${this.serviceUrl}${this.api.models}/references`, {params}).pipe(timeout(this.requestTimeout));
  }

  deleteNamespace(namespace: string, version: string, workspace?: string): Observable<ReferenceReport> {
    return this.http
      .delete<ReferenceReport>(`${this.serviceUrl}${this.api.models}/namespace`, {
        params: {namespace, version, ...workspaceParam(workspace)},
      })
      .pipe(timeout(this.requestTimeout));
  }

  clearWorkspace(backup: boolean, workspace?: string): Observable<ClearWorkspaceResult> {
    return this.http
      .delete<ClearWorkspaceResult>(`${this.serviceUrl}${this.api.models}/workspace`, {
        params: {backup: String(backup), ...workspaceParam(workspace)},
      })
      .pipe(timeout(this.requestTimeout));
  }

  loadNamespacesStructure(onlyAspectModel?: boolean): Observable<WorkspaceStructure> {
    const params = onlyAspectModel ? {onlyAspectModels: 'true'} : {onlyAspectModels: 'false'};
    return this.http.get<WorkspaceStructure>(`${this.serviceUrl}${this.api.models}/namespaces`, {params}).pipe(
      timeout(this.requestTimeout),
      catchError(res => throwError(() => res)),
    );
  }

  getStoragePath(file?: ModelFileLocation): Observable<StoragePathResponse> {
    const params: Record<string, string> = file
      ? {namespace: file.namespace, version: file.version, fileName: file.fileName, ...workspaceParam(file.workspace)}
      : {};
    return this.http.get<StoragePathResponse>(`${this.serviceUrl}${this.api.models}/storage-path`, {params}).pipe(
      timeout(this.requestTimeout),
      catchError(res => throwError(() => res)),
    );
  }

  fetchAllNamespaceFilesContent(): Observable<FileContentModel[]> {
    return this.loadNamespacesStructure().pipe(
      switchMap((workspace: WorkspaceStructure) => {
        const modelMap = new Map<string, ModelData>();
        const fileEntries: Array<FileEntry> = Object.entries(workspace).flatMap(([namespace, versions]) =>
          versions.flatMap(({version, models}) =>
            models.map((model: ModelData) => {
              modelMap.set(model.aspectModelUrn, model);
              return {
                absoluteName: RdfModelUtil.buildAbsoluteFileName(namespace, version, model.name),
                fileName: model.name,
                aspectModelUrn: model.aspectModelUrn,
                modelVersion: model.version,
              };
            }),
          ),
        );

        if (fileEntries.length === 0) {
          return of([]);
        }

        return this.fetchAllAspectMetaModel(fileEntries).pipe(
          map(fileInformations =>
            fileInformations.map(fileInfo => {
              const modelData = modelMap.get(fileInfo.aspectModelUrn);
              return new FileContentModel(
                fileInfo.fileName || modelData?.name || fileInfo.absoluteName?.split(':').pop() || '',
                fileInfo.aspectModelUrn,
                fileInfo.modelVersion || modelData?.version,
                modelData?.existing ?? true,
                fileInfo.aspectModel,
              );
            }),
          ),
        );
      }),
      catchError(() => of([])),
    );
  }

  fetchExportPackage(aspectModelUrn: string): Observable<any> {
    return this.http.get(`${this.serviceUrl}${this.api.package}/export`, {
      headers: new HttpHeaderBuilder().withAspectModelUrn(aspectModelUrn).build(),
      responseType: 'blob' as 'json',
    });
  }

  generateJsonSample(rdfContent: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post<string>(`${this.serviceUrl}${this.api.generate}/json-sample`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => throwError(() => res)),
      );
  }

  generateJsonSchema(rdfContent: string, language: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post<string>(`${this.serviceUrl}${this.api.generate}/json-schema`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
        params: {language},
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => throwError(() => res)),
      );
  }

  migrateAspectModel(rdfContent: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.models}/migrate`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
        responseType: 'text',
      })
      .pipe(timeout(this.requestTimeout));
  }

  generateOpenApiSpec(rdfContent: string, openApi: OpenApi, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post<string>(`${this.serviceUrl}${this.api.generate}/open-api-spec`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
        params: {
          language: openApi.language,
          output: openApi.output,
          baseUrl: openApi.baseUrl,
          includeQueryApi: openApi.includeQueryApi,
          useSemanticVersion: openApi.useSemanticVersion,
          pagingOption: openApi.paging,
          includePost: openApi.includePost || false,
          includePut: openApi.includePut || false,
          includePatch: openApi.includePatch || false,
          resourcePath: openApi.resourcePath,
          ymlProperties: openApi.ymlProperties || '',
          jsonProperties: openApi.jsonProperties || '',
        },
        responseType: openApi.output === 'yaml' ? ('text' as 'json') : 'json',
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => {
          res.error = openApi.output === 'yaml' ? JSON.parse(res.error)?.error : res.error.error;
          return throwError(() => res);
        }),
      );
  }

  generateAsyncApiSpec(rdfContent: string, asyncApi: AsyncApi, sourceLocation?: string): Observable<any> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post<string>(`${this.serviceUrl}${this.api.generate}/async-api-spec`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
        params: {
          language: asyncApi.language,
          output: asyncApi.output,
          applicationId: asyncApi.applicationId,
          channelAddress: asyncApi.channelAddress,
          useSemanticVersion: asyncApi.useSemanticVersion,
          writeSeparateFiles: asyncApi.writeSeparateFiles,
        },
        responseType: asyncApi.writeSeparateFiles ? ('blob' as 'json') : asyncApi.output === 'yaml' ? ('text' as 'json') : 'json',
      })
      .pipe(
        timeout(this.requestTimeout),
        catchError(res => {
          res.error = asyncApi.output === 'yaml' ? JSON.parse(res.error)?.error : res.error.error;
          return throwError(() => res);
        }),
      );
  }

  generateDocumentation(rdfContent: string, language: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.generate}/documentation`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
        params: {
          language: language,
        },
        responseType: 'text',
      })
      .pipe(timeout(this.requestTimeout));
  }

  generateAASX(rdfContent: string, sourceLocation?: string): Observable<any> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http.post(`${this.serviceUrl}${this.api.generate}/aasx`, formData, {
      headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
      responseType: 'blob',
    });
  }

  generateAASasXML(rdfContent: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http.post(`${this.serviceUrl}${this.api.generate}/aas-xml`, formData, {
      headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
      responseType: 'text',
    });
  }

  generateAASasJSON(rdfContent: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http.post(`${this.serviceUrl}${this.api.generate}/aas-json`, formData, {
      headers: new HttpHeaderBuilder().withFileUri(sourceLocation ? sourceLocation : uri.toString()).build(),
      responseType: 'text',
    });
  }

  generateDiagram(rdfContent: string, language: string, format: DiagramFormat, sourceLocation?: string): Observable<Blob> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.generate}/diagram`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation || uri).build(),
        params: {language, format},
        responseType: 'blob',
      })
      .pipe(timeout(this.requestTimeout));
  }

  generateSql(rdfContent: string, language: string, dialect: SqlDialect, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.generate}/sql`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation || uri).build(),
        params: {language, dialect},
        responseType: 'text',
      })
      .pipe(timeout(this.requestTimeout));
  }

  generateJsonLd(rdfContent: string, sourceLocation?: string): Observable<string> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.generate}/json-ld`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation || uri).build(),
        responseType: 'text',
      })
      .pipe(timeout(this.requestTimeout));
  }

  generateJavaClasses(rdfContent: string, options: JavaClassesOptions, sourceLocation?: string): Observable<Blob> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.generate}/java`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation || uri).build(),
        params: {...options},
        responseType: 'blob',
      })
      .pipe(timeout(this.requestTimeout));
  }

  generateParquetPayload(rdfContent: string, sourceLocation?: string): Observable<Blob> {
    const {formData, uri} = this.createAspectModelFormData(rdfContent);
    return this.http
      .post(`${this.serviceUrl}${this.api.generate}/parquet-payload`, formData, {
        headers: new HttpHeaderBuilder().withFileUri(sourceLocation || uri).build(),
        responseType: 'blob',
      })
      .pipe(timeout(this.requestTimeout));
  }

  private createAspectModelFormData(rdfContent: string): {formData: FormData; uri: string} {
    const aspectModel = new File([new Blob([rdfContent], {type: 'text/turtle'})], '', {type: 'text/turtle'});
    const uri = URL.createObjectURL(aspectModel);
    const formData = new FormData();
    formData.append('aspectModel', aspectModel);
    return {formData, uri};
  }
}

function createAasFormData(file: File): FormData {
  const formData = new FormData();
  formData.append('aasFile', file);
  return formData;
}

/** The `workspace` query parameter selecting the workspace of workspace-wide operations; omitted for the default. */
function workspaceParam(workspace?: string): Record<string, string> {
  return workspace ? {workspace} : {};
}
