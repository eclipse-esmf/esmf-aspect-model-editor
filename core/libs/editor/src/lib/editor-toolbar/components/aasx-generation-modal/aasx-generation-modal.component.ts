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

import {LoadedFilesService, ModelApiPort, RdfPort} from '@ame/domain';
import {DialogCloseButtonComponent, FileSaverService} from '@ame/shared';
import {Component, DestroyRef, inject, signal} from '@angular/core';
import {takeUntilDestroyed} from '@angular/core/rxjs-interop';
import {form, FormField} from '@angular/forms/signals';
import {MatButtonModule} from '@angular/material/button';
import {MatOptionModule} from '@angular/material/core';
import {MatDialogModule, MatDialogRef} from '@angular/material/dialog';
import {MatFormFieldModule} from '@angular/material/form-field';
import {MatProgressSpinnerModule} from '@angular/material/progress-spinner';
import {MatSelectModule} from '@angular/material/select';
import {TranslocoDirective} from '@jsverse/transloco';
import {finalize, first, tap} from 'rxjs';

@Component({
  templateUrl: 'aasx-generation-modal.component.html',
  styleUrls: ['aasx-generation-modal.component.scss'],
  imports: [
    DialogCloseButtonComponent,
    MatDialogModule,
    MatFormFieldModule,
    MatProgressSpinnerModule,
    MatButtonModule,
    FormField,
    MatSelectModule,
    MatOptionModule,
    TranslocoDirective,
  ],
})
export class AASXGenerationModalComponent {
  private destroyRef = inject(DestroyRef);
  private fileSaver = inject(FileSaverService);
  private modelApiService = inject(ModelApiPort);
  private rdfService = inject(RdfPort);
  private dialogRef = inject(MatDialogRef<AASXGenerationModalComponent>);
  private loadedFilesService = inject(LoadedFilesService);

  formatModel = signal<{format: 'aasx' | 'xml' | 'json'}>({format: 'aasx'});
  formatForm = form(this.formatModel);
  isGenerating = signal(false);

  /** (x) and Escape: like the Cancel button, not available while the file is generated. */
  requestClose(): void {
    if (!this.isGenerating()) this.dialogRef.close();
  }

  generate() {
    this.isGenerating.set(true);
    const currentFile = this.loadedFilesService.currentLoadedFile;
    const rdfModel = this.rdfService.serializeModel(currentFile.rdfModel);
    const sourceLocation = currentFile.rdfModel.getSourceLocation();
    const selectedFormat = this.formatModel().format;
    const output =
      selectedFormat === 'aasx'
        ? this.modelApiService.generateAASX(rdfModel, sourceLocation)
        : selectedFormat === 'xml'
          ? this.modelApiService.generateAASasXML(rdfModel, sourceLocation)
          : this.modelApiService.generateAASasJSON(rdfModel, sourceLocation);

    output
      .pipe(
        takeUntilDestroyed(this.destroyRef),
        first(),
        tap(content => {
          const contentTypes = {aasx: 'application/aas+zip', xml: 'text/xml', json: 'application/json'};
          const file = new Blob([content], {type: contentTypes[selectedFormat]});

          const aspectName = currentFile.name.endsWith('.ttl') ? currentFile.name.slice(0, -4) : currentFile.name;
          const fileName = `${aspectName}${selectedFormat === 'aasx' ? '.aasx' : `-aas.${selectedFormat}`}`;
          this.fileSaver.download(file, fileName);
        }),
        finalize(() => {
          this.isGenerating.set(false);
          this.dialogRef.close();
        }),
      )
      .subscribe();
  }
}
