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

import {ModelSource} from '@ame/domain';
import {DialogCloseButtonComponent} from '@ame/shared';
import {ChangeDetectionStrategy, Component, inject, signal} from '@angular/core';
import {MatButton} from '@angular/material/button';
import {MAT_DIALOG_DATA, MatDialogActions, MatDialogContent, MatDialogRef, MatDialogTitle} from '@angular/material/dialog';
import {MatIcon} from '@angular/material/icon';
import {MatRadioButton, MatRadioGroup} from '@angular/material/radio';
import {TranslocoDirective} from '@jsverse/transloco';

export interface TargetWorkspaceDialogData {
  workspaces: ModelSource[];
  selected: string | null;
  fileName: string;
}

@Component({
  selector: 'ame-target-workspace-dialog',
  templateUrl: './target-workspace-dialog.component.html',
  styleUrls: ['./target-workspace-dialog.component.scss'],
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DialogCloseButtonComponent,
    MatDialogTitle,
    MatDialogContent,
    MatDialogActions,
    MatButton,
    MatIcon,
    MatRadioGroup,
    MatRadioButton,
    TranslocoDirective,
  ],
})
export class TargetWorkspaceDialogComponent {
  private readonly dialogRef = inject<MatDialogRef<TargetWorkspaceDialogComponent, string>>(MatDialogRef);
  readonly data: TargetWorkspaceDialogData = inject(MAT_DIALOG_DATA);
  readonly selected = signal<string | null>(this.data.selected ?? this.data.workspaces[0]?.path ?? null);

  cancel(): void {
    this.dialogRef.close();
  }

  confirm(): void {
    const selected = this.selected();
    if (selected) this.dialogRef.close(selected);
  }
}
