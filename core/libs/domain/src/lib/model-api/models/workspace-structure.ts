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

import {ModelSource} from './model-sources';

export interface ModelData {
  name: string;
  existing: boolean;
  version: string;
  aspectModelUrn: string;
  source?: ModelSource;
}

export interface WorkspaceStructure {
  [namespace: string]: {
    version: string;
    models: ModelData[];
  }[];
}

/** Returns the models of `namespaceName` in `namespaceVersion`, or an empty list if the namespace is unknown. */
export function getNamespaceModels(
  structure: WorkspaceStructure | null | undefined,
  namespaceName: string,
  namespaceVersion: string,
): ModelData[] {
  return structure?.[namespaceName]?.find(ns => ns?.version === namespaceVersion)?.models ?? [];
}
